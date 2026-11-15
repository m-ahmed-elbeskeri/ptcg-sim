"""Shared plumbing for the trainer: sys.path set-up (python -I safe), env construction, observation ->
torch conversion, teachers for behaviour cloning (Rust bots via VecEnv.teacher_actions, or a scripted
priority policy over action tokens), and the Wilson interval."""
import os
import site
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))
_PYDIR = os.path.dirname(_HERE)  # py/python
for p in (_HERE, _PYDIR):
    if p not in sys.path:
        sys.path.insert(0, p)
# python -I drops the user site-packages (where numpy/torch live on this machine)
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402
import torch  # noqa: E402

from common import ROOT, default_decks, default_pool, ptcg_py  # noqa: E402,F401

LAYOUT = ptcg_py.layout()
K = LAYOUT["kinds"]
Z = LAYOUT["zones"]
VERBS = {n: i for i, n in enumerate(LAYOUT["verbs"])}
KH = 24  # max distinct opponent hand cards kept as a label
KD = 48  # max distinct decklist cards kept as a label


def resolve(path):
    return path if os.path.isabs(path) else os.path.join(ROOT, path)


def ensure_pool(pool):
    pool = resolve(pool)
    if not os.path.exists(pool):
        import subprocess

        print(f"{pool} missing: running tools/build_pool.py")
        subprocess.check_call([sys.executable, "-I", os.path.join(ROOT, "tools", "build_pool.py")], cwd=ROOT)
    return pool


def make_env(cfg_env, n_envs=None, seed=None):
    pool = ensure_pool(cfg_env.get("pool", "data/real_cards.json"))
    decks = default_decks(cfg_env.get("decks", "decks/real/**/*.txt"))
    if not decks:
        raise SystemExit("no decks found: run `python -I tools/build_pool.py` first")
    # co-training with the deck builder (py/python/deckbuild): env.extra_decks = glob(s) of built decks
    # (e.g. "decks/built/cotrain/*.txt"), each listed extra_repeat times so they are dealt that much more often.
    # Off by default (key absent / empty).
    extra = cfg_env.get("extra_decks") or []
    for pat in [extra] if isinstance(extra, str) else extra:
        found = default_decks(pat)
        decks = decks + found * max(1, int(cfg_env.get("extra_repeat", 1)))
        print(f"extra_decks {pat}: {len(found)} decks x{max(1, int(cfg_env.get('extra_repeat', 1)))}")
    # per-archetype dealing weights: env.deck_weights = {pattern: weight}. A deck whose path (relative to the repo,
    # "/" separators) matches a pattern (fnmatch, e.g. "*_Crustle.txt", "decks/real/jp*/*") is listed
    # round(weight) times (the highest matching weight; unmatched decks once), so both seats are dealt it that
    # much more often. Off by default (key absent / empty): the deck list is unchanged.
    # A string is a JSON file of the same {pattern: weight} map (keys starting with "_" are metadata), e.g. the
    # meta-weighted deal written by tools/meta_weights.py.
    dw = load_deck_weights(cfg_env.get("deck_weights"))
    if dw:
        decks = apply_deck_weights(decks, dw)
    env = ptcg_py.VecEnv(
        pool,
        decks,
        n_envs=n_envs or cfg_env.get("n_envs", 512),
        seed=cfg_env.get("seed", 0) if seed is None else seed,
        threads=cfg_env.get("threads", 0),
        max_tokens=cfg_env.get("max_tokens", 112),
        max_actions=cfg_env.get("max_actions", 64),
        track_info=True,
    )
    return env


def rel_path(p):
    """A deck path relative to the repo root with "/" separators (what deck patterns are matched against)."""
    p = os.path.abspath(p)
    try:
        p = os.path.relpath(p, ROOT)
    except ValueError:  # another drive on Windows
        pass
    return p.replace(os.sep, "/")


_CARDS = {}


def _deck_cards(path):
    """Card names in a deck list file ("4 Mega Kangaskhan ex [me1-104]" -> "Mega Kangaskhan ex"), cached."""
    if path not in _CARDS:
        import re

        names = set()
        try:
            with open(path, encoding="utf-8") as f:
                for line in f:
                    m = re.match(r"\s*\d+\s+(.+?)\s*(\[[^\]]*\])?\s*$", line)
                    if m:
                        names.add(m.group(1))
        except OSError:
            pass
        _CARDS[path] = names
    return _CARDS[path]


def match_decks(paths, patterns):
    """Indices of `paths` whose repo-relative path or basename matches any fnmatch pattern (a pattern with no
    wildcard matches as a substring of the basename, e.g. "Crustle"). "has:A,B" matches by content: lists that
    hold every named card (exact card names, e.g. "has:Crustle,Psyduck")."""
    import fnmatch

    pats = [patterns] if isinstance(patterns, str) else list(patterns)
    out = []
    for i, p in enumerate(paths):
        r = rel_path(p)
        b = r.rsplit("/", 1)[-1]
        for pat in pats:
            if pat.startswith("has:"):  # by content: "has:Crustle,Psyduck" = the list holds every named card
                if all(n in _deck_cards(p) for n in (x.strip() for x in pat[4:].split(",")) if n):
                    break
                continue
            if any(c in pat for c in "*?[") and (fnmatch.fnmatchcase(r, pat) or fnmatch.fnmatchcase(b, pat)):
                break
            if not any(c in pat for c in "*?[") and pat in b:
                break
        else:
            continue
        out.append(i)
    return out


def deck_repeats(paths, weights):
    """Copies of each deck in the dealing list under env.deck_weights ({pattern: weight}): the highest
    matching weight, rounded (min 0 = drop the deck), 1 when nothing matches."""
    rep = [None] * len(paths)
    for pat, w in weights.items():
        for i in match_decks(paths, [pat]):
            rep[i] = max(rep[i], float(w)) if rep[i] is not None else float(w)
    return [1 if r is None else max(0, int(round(r))) for r in rep]


def load_deck_weights(dw):
    """env.deck_weights: a {pattern: weight} map, or the path of a JSON file holding one ("_"-keys skipped)."""
    if not dw:
        return {}
    if isinstance(dw, str):
        import json

        with open(resolve(dw), encoding="utf-8") as f:
            dw = json.load(f)
    return {k: v for k, v in dw.items() if not k.startswith("_")}


def apply_deck_weights(decks, weights, log=print):
    rep = deck_repeats(decks, weights)
    out = [d for d, r in zip(decks, rep) for _ in range(r)]
    for pat, w in list(weights.items())[:12]:
        n = len(match_decks(decks, [pat]))
        log(f"deck_weights {pat}: {n} decks x{w}")
    if len(weights) > 12:
        log(f"deck_weights: ... {len(weights) - 12} more patterns")
    log(f"deck_weights: {len(decks)} decks -> {len(out)} dealing slots")
    if not out:
        raise SystemExit("deck_weights dropped every deck")
    return out


class ObsBatch:
    """Device tensors for one observe(): full (N, T, *) shapes plus the used lengths."""

    __slots__ = ("ti", "tf", "tlen", "ai", "af", "am", "nact", "seat", "tlen_np", "nact_np", "seat_np")
    # (T, A) are cut to the batch's max tok_len / n_actions before the host->device copy

    def __init__(self, obs, device):
        t = max(int(obs["tok_len"].max()), 1)
        a = max(int(obs["n_actions"].max()), 1)
        self.ti = torch.from_numpy(obs["tok_int"][:, :t]).to(device)
        self.tf = torch.from_numpy(obs["tok_float"][:, :t]).to(device)
        self.tlen = torch.from_numpy(obs["tok_len"]).to(device)
        self.ai = torch.from_numpy(obs["act_int"][:, :a]).to(device)
        self.af = torch.from_numpy(obs["act_float"][:, :a]).to(device)
        self.am = torch.from_numpy(obs["act_mask"][:, :a]).to(device)
        self.nact = torch.from_numpy(obs["n_actions"]).to(device)
        self.seat = torch.from_numpy(obs["seat"]).to(device).long()
        # host copies for planning (bucket shapes, row subsets) without device syncs
        self.tlen_np = obs["tok_len"].astype(np.int64)
        self.nact_np = obs["n_actions"].astype(np.int64)
        self.seat_np = obs["seat"].astype(np.int64)


def trimmed(ti, tf, tlen, ai, af, am, nact):
    """Cut padding columns (T to max tok_len, A to max n_actions) and cast for the model."""
    t = int(tlen.max())
    a = max(int(nact.max()), 1)
    return (ti[:, :t].long(), tf[:, :t].float(), tlen.long(), ai[:, :a].long(), af[:, :a].float(), am[:, :a].bool())


def sample_masked(logits, greedy=False):
    if greedy:
        return logits.argmax(-1)
    g = -torch.log(-torch.log(torch.rand_like(logits).clamp_(1e-9, 1.0)))
    return (logits + g).argmax(-1)


# ---------------------------------------------------------------------------- teachers
class RustTeacher:
    """A Rust bot ("heuristic", "greedy:N", "mcts:N", "random") as the BC teacher: VecEnv.teacher_actions
    returns the move the bot would play for every env's acting seat, from that seat's own view (search
    bots determinize), as an index into the current action tokens."""

    def __init__(self, kind):
        self.kind = kind

    def act_env(self, env, seed):
        return env.teacher_actions(self.kind, seed=seed).astype(np.int64)


def make_teacher(kind, env, device, temp=1.0):
    """'scripted' -> Teacher (Python priority policy), else a Rust bot kind -> RustTeacher."""
    if kind == "scripted":
        ci, cf = env.card_table()
        return Teacher(ci, cf, device, temp=temp)
    env.teacher_actions(kind, envs=[])  # validates the kind string
    return RustTeacher(kind)


class Teacher:
    """Scripted priority policy over action tokens (a cheap Python stand-in for the Rust bots; kept
    as the `bc.teacher: scripted` option). Play Pokémon / evolve / attach / Trainers / abilities
    first, then attack with the biggest hit, never retreat unless forced; KO-friendly targeting."""

    def __init__(self, card_ints, card_floats, device, temp=1.0):
        ci = torch.as_tensor(card_ints, dtype=torch.long)
        cf = torch.as_tensor(card_floats, dtype=torch.float32)
        z = torch.zeros(1, dtype=torch.float32)
        self.hp = torch.cat([z, cf[:, 0]]).to(device)
        self.kind = torch.cat([torch.zeros(1, dtype=torch.long) - 1, ci[:, 0]]).to(device)
        self.retreat = torch.cat([z, ci[:, 5].float()]).to(device)
        self.temp = temp
        v = torch.zeros(len(LAYOUT["verbs"]) + 1)
        for n, s in [("setup_active", 0), ("setup_bench", 10), ("setup_done", 0), ("play_basic", 40), ("evolve", 50),
                     ("attach", 30), ("trainer", 25), ("ability", 28), ("retreat", -5), ("attack", 15),
                     ("end_turn", 5), ("promote", 0), ("pick", 20), ("stop_pick", 0), ("pick_slot", 10),
                     ("pick_opt", 10), ("stadium_act", 15), ("other", 5)]:
            if n in VERBS:
                v[VERBS[n]] = s
        self.base = v.to(device)

    @torch.no_grad()
    def act(self, ti, tf, ai, af, am):
        verb = ai[..., 0].long().clamp(0, self.base.shape[0] - 1)
        src = ai[..., 1].long().clamp(0, self.hp.shape[0] - 1)
        side = ai[..., 2].long()
        tgt = ai[..., 9].long()
        s = self.base[verb].clone()
        has_t = tgt >= 0
        tsafe = tgt.clamp(min=0)
        t_zone = torch.gather(ti[..., 2].long(), 1, tsafe)
        t_hpleft = torch.gather(tf[..., 2].float(), 1, tsafe) * has_t  # HP left / 100 (POKEMON tokens)
        hp = self.hp[src]
        s = s + torch.where(verb == VERBS["setup_active"], hp * 10 - 2 * self.retreat[src], torch.zeros_like(s))
        s = s + torch.where(verb == VERBS["play_basic"], hp, torch.zeros_like(s))
        s = s + torch.where((verb == VERBS["attach"]) & (t_zone == Z["active"]), torch.full_like(s, 5), torch.zeros_like(s))
        s = s + torch.where(verb == VERBS["attack"], af[..., 1].float() * 10, torch.zeros_like(s))
        s = s + torch.where(verb == VERBS["promote"], t_hpleft * 10, torch.zeros_like(s))
        s = s + torch.where((verb == VERBS["pick"]) & (self.kind[src] == 0), torch.full_like(s, 5), torch.zeros_like(s))
        ps = verb == VERBS["pick_slot"]
        s = s + torch.where(ps & (side == 2), 10 - t_hpleft * 10, torch.zeros_like(s))
        s = s + torch.where(ps & (side == 1), t_hpleft * 10, torch.zeros_like(s))
        s = s / max(self.temp, 1e-3)
        s = s.masked_fill(~am.bool(), float("-inf"))
        return sample_masked(s)


# ---------------------------------------------------------------------------- token card lists
@torch.no_grad()
def extract_cards(ti, tf, kind, zone, k):
    """(No longer used for labels: those come from VecEnv.hidden_labels().)
    Per row: up to k (card id + 1, copies) of my own tokens of `kind` in `zone` (owner 0).
    Returns ids (N, k) long (0 = empty) and counts (N, k) float."""
    m = (ti[..., 0] == kind) & (ti[..., 2] == zone) & (ti[..., 3] == 0)
    T = ti.shape[1]
    score = m.float() * (T - torch.arange(T, device=ti.device, dtype=torch.float32))
    kk = min(k, T)
    val, idx = score.topk(kk, dim=1)
    ok = val > 0
    ids = torch.gather(ti[..., 1].long(), 1, idx) * ok
    if kind == K["decklist"]:
        cnt = torch.gather(tf[..., 0].float(), 1, idx) * 4.0
    else:
        cnt = torch.gather(tf[..., 0].float(), 1, idx) * 4.0
    cnt = cnt.round() * ok
    if kk < k:
        pad = k - kk
        ids = torch.nn.functional.pad(ids, (0, pad))
        cnt = torch.nn.functional.pad(cnt, (0, pad))
    return ids, cnt


def wilson(w, n, z=1.96):
    """95% Wilson interval for a win rate (draws counted as half a win by the caller)."""
    if n <= 0:
        return 0.0, 0.0, 1.0
    p = w / n
    den = 1 + z * z / n
    c = (p + z * z / (2 * n)) / den
    h = z * np.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / den
    return p, max(0.0, c - h), min(1.0, c + h)
