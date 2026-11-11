"""Search distillation (AlphaZero-style expert iteration), trainer side + the shard format shared with
py/python/search/distill_worker.py.

The worker plays games with ISMCTS (`mode=is`) and writes, for every searched decision, the learner's own
observation (the observe() token arrays), the root visit distribution over the legal actions (temperature 1),
the search's root value, the acting seat and the game outcome, as shards DIR/shard_<time>_<n>.npz. The trainer
(train.py, config block `distill`, off when absent) samples a minibatch from the newest shards after each PPO
update and takes one extra optimizer step on

    loss = weight * CE(policy, visits) + value_weight * BCE(value, target)
    target = (1 - q_mix) * outcome + q_mix * search value        (q_mix 0 = the game outcome only)

as a separate eager step (never inside ppo.TrainGraphs, so CUDA graphs / torch.compile of the PPO step are
untouched). Config (train.py):

    distill:
      dir: runs/distill/vast_next   # shard folder (relative to py/python/train, or absolute)
      weight: 0.5                   # policy CE weight
      value_weight: 0.25            # value BCE weight
      batch: 1024                   # rows per distill step
      max_age_min: 180              # ignore shards older than this (file mtime)
      every: 1                      # a distill step every N PPO updates
      steps: 1                      # distill steps each time
      max_rows: 200000              # newest rows kept in RAM
      q_mix: 0.0                    # value target mix of the search value
      target_only: false            # true: only rows of the searched deck's seat (not the opponent's)

train.csv gets distill_ce, distill_kl (CE minus the target entropy), distill_value, distill_samples (rows in
the buffer), distill_age (mean age of the sampled rows, minutes), distill_shards, distill_s.

Shard arrays (row = one searched decision; token / action axes trimmed to the shard's max tok_len / n_actions,
zero padded):
    ti int16 (n, T', NI)   tf float16 (n, T', NF)   tlen int16 (n,)
    ai int16 (n, A', NAI)  af float16 (n, A', NAF)  am bool (n, A')   nact int16 (n,)
    pi float32 (n, A')     root visit distribution over the legal actions (sums to 1, 0 at illegal)
    q float32 (n,)         search value, P(acting seat wins)
    vnet float32 (n,)      the net's value at the root
    z float32 (n,)         outcome for the acting seat: 1 win / 0 loss / 0.5 draw
    seat int8 (n,)         acting seat
    target bool (n,)       the acting seat plays the deck from the worker's --decks list
    deck int16 (n,)        index of that deck entry in --decks (-1: the meta-dealt opponent deck)
    update int32 (n,)      trainer update of the checkpoint that searched
    version int32 ()       SHARD_VERSION
"""
import glob
import os
import time

import numpy as np
import torch
import torch.nn.functional as F

SHARD_VERSION = 1
OBS_KEYS = ("ti", "tf", "tlen", "ai", "af", "am", "nact")
ROW_KEYS = ("pi", "q", "vnet", "z", "seat", "target", "deck", "update")
DTYPES = {"ti": np.int16, "tf": np.float16, "tlen": np.int16, "ai": np.int16, "af": np.float16, "am": np.bool_,
          "nact": np.int16, "pi": np.float32, "q": np.float32, "vnet": np.float32, "z": np.float32, "seat": np.int8,
          "target": np.bool_, "deck": np.int16, "update": np.int32}


# ---------------------------------------------------------------------------- shards
def obs_row(obs, i):
    """One decision of an observe() dict, untrimmed, in shard dtypes."""
    return {"ti": obs["tok_int"][i].astype(np.int16), "tf": obs["tok_float"][i].astype(np.float16),
            "tlen": np.int16(obs["tok_len"][i]), "ai": obs["act_int"][i].astype(np.int16),
            "af": obs["act_float"][i].astype(np.float16), "am": obs["act_mask"][i].copy(), "nact": np.int16(obs["n_actions"][i])}


def stack_rows(rows):
    """List of row dicts (obs_row + ROW_KEYS, pi of any length >= nact) -> shard dict trimmed to the max lengths."""
    n = len(rows)
    t = max(1, max(int(r["tlen"]) for r in rows))
    a = max(1, max(int(r["nact"]) for r in rows))
    out = {}
    for k in ("ti", "tf"):
        out[k] = np.stack([r[k][:t] for r in rows]).astype(DTYPES[k])
    for k in ("ai", "af", "am"):
        out[k] = np.stack([r[k][:a] for r in rows]).astype(DTYPES[k])
    pi = np.zeros((n, a), np.float32)
    for j, r in enumerate(rows):
        p = np.asarray(r["pi"], np.float32)[:a]
        pi[j, :len(p)] = p
    out["pi"] = pi
    for k in ("tlen", "nact", "q", "vnet", "z", "seat", "target", "deck", "update"):
        out[k] = np.asarray([r[k] for r in rows], DTYPES[k])
    return out


def write_shard(d, data, tag=None):
    """Atomic write (tmp + rename) of a shard dict to d/shard_<time>_<tag>.npz; returns the path."""
    os.makedirs(d, exist_ok=True)
    tag = f"{os.getpid()}_{int(time.time() * 1000) % 1000000}" if tag is None else tag
    name = f"shard_{time.strftime('%Y%m%d-%H%M%S')}_{tag}.npz"
    tmp = os.path.join(d, "." + name + ".tmp")
    with open(tmp, "wb") as f:
        np.savez_compressed(f, version=np.int32(SHARD_VERSION), **data)
    path = os.path.join(d, name)
    os.replace(tmp, path)
    return path


def read_shard(path):
    with np.load(path) as z:
        if int(z["version"]) != SHARD_VERSION:
            raise ValueError(f"{path}: shard version {int(z['version'])} != {SHARD_VERSION}")
        return {k: z[k] for k in OBS_KEYS + ROW_KEYS}


def prune_shards(d, max_shards=0, max_gb=0.0):
    """Delete the oldest shards beyond max_shards files / max_gb total (0 = no limit). Returns #deleted."""
    fs = []
    for p in glob.glob(os.path.join(d, "shard_*.npz")):
        try:
            st = os.stat(p)
        except OSError:
            continue
        fs.append((st.st_mtime, st.st_size, p))
    fs.sort(reverse=True)  # newest first
    keep_n, keep_b, gone = 0, 0, 0
    for _, sz, p in fs:
        keep_n += 1
        keep_b += sz
        if (max_shards and keep_n > max_shards) or (max_gb and keep_b > max_gb * 2**30):
            try:
                os.remove(p)
                gone += 1
            except OSError:
                pass
    return gone


def pad_batch(parts, T=None, A=None):
    """parts: list of (shard dict, row indices) -> one batch dict padded to the batch max (or T / A)."""
    n = sum(len(ix) for _, ix in parts)
    t = T or max(int(s["tlen"][ix].max()) for s, ix in parts if len(ix))
    a = A or max(int(s["nact"][ix].max()) for s, ix in parts if len(ix))
    s0 = parts[0][0]
    NI, NF, NAI, NAF = s0["ti"].shape[2], s0["tf"].shape[2], s0["ai"].shape[2], s0["af"].shape[2]
    out = {"ti": np.zeros((n, t, NI), np.int16), "tf": np.zeros((n, t, NF), np.float16),
           "ai": np.zeros((n, a, NAI), np.int16), "af": np.zeros((n, a, NAF), np.float16),
           "am": np.zeros((n, a), bool), "pi": np.zeros((n, a), np.float32)}
    for k in ("tlen", "nact", "q", "vnet", "z", "seat", "target", "deck", "update"):
        out[k] = np.zeros(n, DTYPES[k])
    o = 0
    for s, ix in parts:
        m = len(ix)
        if not m:
            continue
        ts, as_ = min(t, s["ti"].shape[1]), min(a, s["ai"].shape[1])
        out["ti"][o:o + m, :ts] = s["ti"][ix, :ts]
        out["tf"][o:o + m, :ts] = s["tf"][ix, :ts]
        for k in ("ai", "af", "am", "pi"):
            out[k][o:o + m, :as_] = s[k][ix, :as_]
        for k in ("tlen", "nact", "q", "vnet", "z", "seat", "target", "deck", "update"):
            out[k][o:o + m] = s[k][ix]
        o += m
    return out


# ---------------------------------------------------------------------------- trainer side
class DistillSource:
    """The newest shards of a folder in RAM (age-limited, newest max_rows rows), sampled uniformly by row."""

    def __init__(self, d, max_age_min=180.0, max_rows=200000, target_only=False, seed=0):
        self.dir = d
        self.max_age = float(max_age_min) * 60.0
        self.max_rows = int(max_rows)
        self.target_only = bool(target_only)
        self.cache = {}  # path -> (mtime, shard dict, usable rows)
        self.rng = np.random.default_rng(seed + 9091)
        self.last_scan = 0.0
        self.errors = 0

    def refresh(self, min_interval=5.0):
        now = time.time()
        if now - self.last_scan < min_interval:
            return
        self.last_scan = now
        fs = []
        for p in glob.glob(os.path.join(self.dir, "shard_*.npz")):
            try:
                mt = os.path.getmtime(p)
            except OSError:
                continue
            if self.max_age <= 0 or now - mt <= self.max_age:
                fs.append((mt, p))
        fs.sort(reverse=True)
        keep, rows = {}, 0
        for mt, p in fs:
            if rows >= self.max_rows:
                break
            c = self.cache.get(p)
            if c is None or c[0] != mt:
                try:
                    s = read_shard(p)
                except Exception as e:  # noqa: BLE001  (a half-deleted / foreign file must not stop training)
                    self.errors += 1
                    print(f"  [distill] skip {os.path.basename(p)}: {type(e).__name__}: {e}", flush=True)
                    continue
                use = np.nonzero(s["target"])[0] if self.target_only else np.arange(len(s["z"]))
                use = use[s["nact"][use] > 1]
                c = (mt, s, use)
            keep[p] = c
            rows += len(c[2])
        self.cache = keep

    @property
    def rows(self):
        return sum(len(c[2]) for c in self.cache.values())

    def sample(self, batch):
        """-> padded batch dict (pad_batch) plus 'age_min' (mean age of the rows' shards), or None if empty."""
        items = [c for c in self.cache.values() if len(c[2])]
        if not items:
            return None
        sizes = np.array([len(c[2]) for c in items], np.float64)
        pick = self.rng.choice(len(items), size=batch, p=sizes / sizes.sum())
        now = time.time()
        parts, age = [], 0.0
        for j in np.unique(pick):
            k = int((pick == j).sum())
            mt, s, use = items[j]
            ix = np.sort(use[self.rng.integers(0, len(use), size=k)])
            parts.append((s, ix))
            age += k * (now - mt) / 60.0
        b = pad_batch(parts)
        b["age_min"] = age / batch
        return b


def batch_tensors(b, device):
    x = (torch.from_numpy(b["ti"]).to(device).long(), torch.from_numpy(b["tf"]).to(device).float(),
         torch.from_numpy(b["tlen"]).to(device).long(), torch.from_numpy(b["ai"]).to(device).long(),
         torch.from_numpy(b["af"]).to(device).float(), torch.from_numpy(b["am"]).to(device).bool())
    return x, torch.from_numpy(b["pi"]).to(device), torch.from_numpy(b["z"]).to(device), torch.from_numpy(b["q"]).to(device)


def distill_loss(model, x, pi, z, q, weight=0.5, value_weight=0.25, q_mix=0.0, amp=torch.bfloat16):
    """(loss, ce, kl, value_bce) of the policy / value heads against the search targets."""
    with torch.autocast("cuda", dtype=amp, enabled=x[0].is_cuda):
        logits, v, _ = model(*x)
    am = x[5]
    logp = torch.log_softmax(logits.float(), -1)
    logp = torch.where(am, logp, torch.zeros_like(logp))
    pi = pi * am
    pi = pi / pi.sum(-1, keepdim=True).clamp(min=1e-8)
    ce = -(pi * logp).sum(-1).mean()
    ent = -(pi * torch.log(pi.clamp(min=1e-12))).sum(-1).mean()
    tgt = (1.0 - q_mix) * z + q_mix * q
    vl = F.binary_cross_entropy_with_logits(v.float(), tgt)
    loss = weight * ce + value_weight * vl
    return loss, ce, ce - ent, vl


class Distiller:
    """train.py hook: step(model, opt, ppo_cfg, amp) -> stats dict (distill_* keys) after a PPO update."""

    KEYS = ("distill_ce", "distill_kl", "distill_value", "distill_samples", "distill_age", "distill_shards", "distill_s")

    def __init__(self, cfg, base_dir, device, seed=0):
        d = cfg["dir"]
        self.dir = d if os.path.isabs(d) else os.path.join(base_dir, d)
        self.cfg = cfg
        self.device = device
        self.weight = float(cfg.get("weight", 0.5))
        self.value_weight = float(cfg.get("value_weight", 0.25))
        self.batch = int(cfg.get("batch", 1024))
        self.every = max(1, int(cfg.get("every", 1)))
        self.steps = max(1, int(cfg.get("steps", 1)))
        self.q_mix = float(cfg.get("q_mix", 0.0))
        self.src = DistillSource(self.dir, cfg.get("max_age_min", 180), cfg.get("max_rows", 200000),
                                 cfg.get("target_only", False), seed=seed)
        print(f"distill: {self.dir} weight {self.weight} value_weight {self.value_weight} batch {self.batch} "
              f"every {self.every} x{self.steps} max_age {cfg.get('max_age_min', 180)} min", flush=True)

    def empty(self):
        return {k: "" for k in self.KEYS}

    def step(self, model, opt, ppo_cfg, amp, update):
        if update % self.every:
            return self.empty()
        t0 = time.perf_counter()
        self.src.refresh()
        out = self.empty()
        out["distill_samples"] = self.src.rows
        out["distill_shards"] = len(self.src.cache)
        if not self.src.rows:
            out["distill_s"] = time.perf_counter() - t0
            return out
        params = [p for p in model.parameters() if p.requires_grad]
        model.train()
        acc = np.zeros(4)
        age = 0.0
        for _ in range(self.steps):
            b = self.src.sample(self.batch)
            x, pi, z, q = batch_tensors(b, self.device)
            opt.zero_grad(set_to_none=True)
            loss, ce, kl, vl = distill_loss(model, x, pi, z, q, self.weight, self.value_weight, self.q_mix, amp)
            loss.backward()
            torch.nn.utils.clip_grad_norm_(params, ppo_cfg.get("grad_clip", 1.0))
            opt.step()
            opt.zero_grad(set_to_none=True)
            acc += torch.stack([loss, ce, kl, vl]).detach().float().cpu().numpy()
            age += b["age_min"]
        acc /= self.steps
        out.update({"distill_ce": acc[1], "distill_kl": acc[2], "distill_value": acc[3], "distill_age": age / self.steps,
                    "distill_s": time.perf_counter() - t0})
        return out


def make_distiller(cfg, base_dir, device):
    dc = cfg.get("distill")
    if not dc or not dc.get("dir") or dc.get("enabled", True) is False:
        return None
    return Distiller(dc, base_dir, device, seed=cfg.get("seed", 0))
