"""Opponent league: current policy (self-play), past snapshots picked by PFSP, and Rust bots.

Each env gets an opponent when its game ends (assignments never change mid-game):
  ("self", -1)        both seats are the learner
  ("snap", k)         seat `opp_seat` is played by snapshot k (a frozen copy of an older learner)
  ("bot", kind)       seat `opp_seat` is a Rust bot (VecEnv.set_bot)
PFSP: snapshot k is drawn with weight f(p_k) = (1 - p_k)^pfsp_pow + 0.02, where p_k is the
learner's (Beta(1,1)-smoothed, exponentially decayed) win rate against it, so the snapshots it
loses to are played most.

Exploiters (league.exploiters, off by default): {dir, weight, refresh, max, pfsp_pow}. Every `refresh`
learner updates, League.refresh_exploiters() scans `dir` for exploiter snapshots written by
exploit.py (a separate process; <dir>/*.pt, each {"model": fp16 state_dict, "meta": {...}}) and loads
the new ones. They play like snapshots (kind SNAP, ids from EXP_BASE up, label "exp:<id>"): a new
game draws the exploiter category with probability `weight` (relative to self / snapshots / bots),
then PFSP among the exploiters, so the ones that still beat the learner are played most. At most
`max` are kept (oldest dropped). A file whose tensor shapes differ from the learner's is skipped.
With no exploiter loaded, sampling is exactly the old layout (same RNG draws).
"""
import collections
import copy
import glob
import os

import numpy as np
import torch

SELF, SNAP, BOT = 0, 1, 2
EXP_BASE = 1 << 20  # exploiter ids (kind SNAP) start here, apart from learner snapshot ids


class Record:
    """Decayed win/loss record: p = (w + 1) / (n + 2)."""

    def __init__(self, decay=0.995):
        self.w = 0.0
        self.n = 0.0
        self.decay = decay

    def add(self, r):
        self.w = self.w * self.decay + r
        self.n = self.n * self.decay + 1.0

    @property
    def p(self):
        return (self.w + 1.0) / (self.n + 2.0)

    def state(self):
        return (self.w, self.n)


def _half(sd):
    return {k: v.half() if v.is_floating_point() else v for k, v in sd.items()}


class League:
    def __init__(self, cfg, rng=None):
        self.p_self = cfg.get("self", 0.5)
        self.p_snap = cfg.get("snapshots", 0.3)
        self.bots = dict(cfg.get("bots", {"heuristic": 0.15, "greedy:1": 0.03, "random": 0.02}))
        self.max_snapshots = cfg.get("max_snapshots", 8)
        self.pfsp_pow = cfg.get("pfsp_pow", 2.0)
        ex = cfg.get("exploiters") or {}
        self.exp_dir = ex.get("dir") if ex.get("dir") and ex.get("weight", 0) > 0 else None
        self.p_exp = float(ex.get("weight", 0.0)) if self.exp_dir else 0.0
        self.exp_refresh = int(ex.get("refresh", 10))
        self.exp_max = int(ex.get("max", 8))
        self.exp_pow = float(ex.get("pfsp_pow", self.pfsp_pow))
        # all snapshots stay on the GPU by default (~17 MB each): with fewer slots than snapshots the LRU
        # re-built nets (deepcopy + load_state_dict) every rollout step
        self.max_gpu_nets = cfg.get("max_gpu_nets", self.max_snapshots + (self.exp_max if self.exp_dir else 0))
        self.rng = rng or np.random.default_rng(cfg.get("seed", 0))
        self.snaps = collections.OrderedDict()  # id -> {"state": cpu state_dict (fp16), "update": int}
        self.rec = collections.defaultdict(Record)  # "snap:k" / "exp:k" / "bot:kind" -> Record
        self.next_id = 0
        self._gpu = collections.OrderedDict()  # snapshot id -> net on device
        self.lifetime = collections.Counter()  # games per opponent label
        self.exps = collections.OrderedDict()  # exploiter id -> {"state", "file", "meta"}
        self.exp_files = {}  # file basename -> id (-1: skipped)
        self.next_exp = EXP_BASE
        self.retired = collections.OrderedDict()  # evicted opponents still seated in running games

    # ------------------------------------------------------------------ snapshots
    def add_snapshot(self, model, update):
        sd = {k: v.detach().to("cpu", copy=True).half() if v.is_floating_point() else v.detach().cpu().clone() for k, v in model.state_dict().items()}
        k = self.next_id
        self.next_id += 1
        self.snaps[k] = {"state": sd, "update": update}
        while len(self.snaps) > self.max_snapshots:
            old, v = self.snaps.popitem(last=False)
            self._retire(old, v["state"])
        return k

    def _retire(self, k, state):
        # an evicted opponent can still be seated in games already running: keep its weights (CPU, fp16)
        # until those games end; new games no longer sample it. Bounded: games outlive a few evictions at most.
        if not hasattr(self, "retired"):
            self.retired = collections.OrderedDict()
        self.retired[k] = state
        while len(self.retired) > 64:
            old, _ = self.retired.popitem(last=False)
            self._gpu.pop(old, None)

    def _state(self, k):
        if k >= EXP_BASE and k in self.exps:
            return self.exps[k]["state"]
        if k < EXP_BASE and k in self.snaps:
            return self.snaps[k]["state"]
        return self.retired[k]

    def snapshot_net(self, k, template, device):
        """A frozen net for snapshot (or exploiter) k (LRU cache of max_gpu_nets on the device)."""
        if k in self._gpu:
            self._gpu.move_to_end(k)
            return self._gpu[k]
        net = copy.deepcopy(template).to(device)
        net.load_state_dict({kk: v.float() if v.is_floating_point() else v for kk, v in self._state(k).items()})
        net.eval()
        for p in net.parameters():
            p.requires_grad_(False)
            p.grad = None  # deepcopy also copied the learner's grads
        self._gpu[k] = net
        while len(self._gpu) > self.max_gpu_nets:
            self._gpu.popitem(last=False)
        return net

    def pfsp_weights(self):
        ids = list(self.snaps.keys())
        w = np.array([(1.0 - self.rec[f"snap:{k}"].p) ** self.pfsp_pow + 0.02 for k in ids])
        return ids, w / w.sum() if len(w) else w

    # ------------------------------------------------------------------ exploiters
    def exp_weights(self):
        ids = list(self.exps.keys())
        w = np.array([(1.0 - self.rec[f"exp:{k}"].p) ** self.exp_pow + 0.02 for k in ids])
        return ids, w / w.sum() if len(w) else w

    def add_exploiter(self, sd, name, meta=None):
        k = self.next_exp
        self.next_exp += 1
        self.exps[k] = {"state": _half(sd), "file": name, "meta": meta or {}}
        self.exp_files[name] = k
        while len(self.exps) > self.exp_max:
            old, v = self.exps.popitem(last=False)
            self._retire(old, v["state"])
        return k

    def refresh_exploiters(self, template=None, log=lambda s: print(s, flush=True)):
        """Load the exploiter snapshots that appeared in exp_dir since the last scan; returns their ids."""
        if not self.exp_dir or not os.path.isdir(self.exp_dir):
            return []
        ref = None if template is None else {k: tuple(v.shape) for k, v in template.state_dict().items()}
        new = []
        for f in sorted(glob.glob(os.path.join(self.exp_dir, "*.pt")), key=os.path.getmtime):
            b = os.path.basename(f)
            if b in self.exp_files:
                continue
            try:
                ck = torch.load(f, map_location="cpu", weights_only=False)
            except Exception as e:  # noqa: BLE001  (half-copied file: retry at the next scan)
                log(f"  [league] exploiter {b}: unreadable ({type(e).__name__}); retry later")
                continue
            sd = ck.get("model", ck)
            if ref is not None and {k: tuple(v.shape) for k, v in sd.items()} != ref:
                log(f"  [league] exploiter {b}: architecture differs from the learner, skipped")
                self.exp_files[b] = -1
                continue
            new.append(self.add_exploiter(sd, b, ck.get("meta", {})))
        for k in new:
            if k in self.exps:
                m = self.exps[k]["meta"]
                log(f"  [league] + exploiter exp:{k} <- {self.exps[k]['file']} (gen {m.get('gen')}, "
                    f"{100 * m.get('wr', float('nan')):.0f}% vs main u{m.get('main_update')})")
        return [k for k in new if k in self.exps]

    # ------------------------------------------------------------------ sampling
    def sample(self, n):
        """n opponents: arrays kind (SELF/SNAP/BOT), arg (snapshot / exploiter id or bot index), opp_seat."""
        bot_names = list(self.bots.keys())
        if self.exps:  # category 2 = exploiters, bots from 3; without exploiters the old layout exactly
            ws = [self.p_self, self.p_snap if self.snaps else 0.0, self.p_exp] + [self.bots[b] for b in bot_names]
            b0 = 3
        else:
            ws = [self.p_self, self.p_snap if self.snaps else 0.0] + [self.bots[b] for b in bot_names]
            b0 = 2
        ws = np.array(ws, dtype=np.float64)
        ws = ws / ws.sum()
        c = self.rng.choice(len(ws), size=n, p=ws)
        kind = np.where(c == 0, SELF, np.where(c < b0, SNAP, BOT))
        arg = np.full(n, -1, dtype=np.int64)
        bot = c >= b0
        arg[bot] = c[bot] - b0
        sn = c == 1
        if sn.any():
            ids, w = self.pfsp_weights()
            arg[sn] = np.array(ids)[self.rng.choice(len(ids), size=int(sn.sum()), p=w)]
        ex = (c == 2) & (b0 == 3)
        if ex.any():
            ids, w = self.exp_weights()
            arg[ex] = np.array(ids)[self.rng.choice(len(ids), size=int(ex.sum()), p=w)]
        seat = self.rng.integers(0, 2, size=n)
        seat[kind == SELF] = -1
        return kind, arg, seat, bot_names

    def apply(self, env, ids, kind, arg, seat, bot_names, state):
        """Assign opponents to envs `ids` (numpy array) and update `state` (dict of numpy arrays)."""
        if len(ids) == 0:
            return
        # clear old bots first (an env can't have two bot seats)
        old_bot = state["kind"][ids] == BOT
        if old_bot.any():
            ob = [int(i) for i in ids[old_bot]]
            env.set_bot(0, None, ob)
            env.set_bot(1, None, ob)
        state["kind"][ids] = kind
        state["arg"][ids] = arg
        state["seat"][ids] = seat
        b = kind == BOT
        if b.any():
            for bi, name in enumerate(bot_names):
                for s in (0, 1):
                    m = b & (arg == bi) & (seat == s)
                    if m.any():
                        env.set_bot(s, name, [int(i) for i in ids[m]])

    def label(self, kind, arg, bot_names):
        if kind == SELF:
            return "self"
        if kind == SNAP:
            return f"exp:{arg}" if arg >= EXP_BASE else f"snap:{arg}"
        return f"bot:{bot_names[arg]}"

    def report(self, kind, arg, bot_names, learner_score):
        """learner_score: 1 win, 0 loss, 0.5 draw."""
        lab = self.label(kind, arg, bot_names)
        self.lifetime[lab] += 1
        if kind != SELF:
            self.rec[lab].add(learner_score)

    # ------------------------------------------------------------------ persistence
    def state_dict(self):
        sd = {
            "snaps": list(self.snaps.items()),
            "rec": {k: v.state() for k, v in self.rec.items()},
            "next_id": self.next_id,
            "lifetime": dict(self.lifetime),
        }
        if self.exp_dir:  # exploiter weights stay in their files; keep which file is which id
            sd["exp_files"] = dict(self.exp_files)
            sd["exp_live"] = [(k, v["file"]) for k, v in self.exps.items()]
            sd["next_exp"] = self.next_exp
        return sd

    def load_state_dict(self, sd):
        self.snaps = collections.OrderedDict(sd["snaps"])
        for k, (w, n) in sd["rec"].items():
            r = self.rec[k]
            r.w, r.n = w, n
        self.next_id = sd["next_id"]
        self.lifetime = collections.Counter(sd.get("lifetime", {}))
        self._gpu.clear()
        if self.exp_dir and "exp_live" in sd:  # re-read the live exploiters under their old ids
            self.next_exp = sd.get("next_exp", EXP_BASE)
            self.exp_files = {b: -1 for b in sd.get("exp_files", {})}
            for k, b in sd["exp_live"]:
                f = os.path.join(self.exp_dir, b)
                if os.path.exists(f):
                    ck = torch.load(f, map_location="cpu", weights_only=False)
                    self.exps[k] = {"state": _half(ck.get("model", ck)), "file": b, "meta": ck.get("meta", {})}
                    self.exp_files[b] = k

    def summary(self):
        parts = []
        for k, r in sorted(self.rec.items()):
            if k.startswith("snap:") and int(k[5:]) not in self.snaps:
                continue
            if k.startswith("exp:") and int(k[4:]) not in self.exps:
                continue
            parts.append(f"{k}={r.p:.2f}({r.n:.0f})")
        return " ".join(parts)
