"""Equivalence check for the ptcg_py bindings: two builds must return byte-identical arrays.

Runs fixed-seed scenarios (self-play, bots, token / action truncation, track_info off, skipped
observes, leak_check in the middle, 4096 envs) and records a SHA-256 digest of every array that
observe() / step() returns, plus stats(), games_played(), deck_ids(), describe_actions() samples
and card_table(). Run it once per build, then compare:

    python -I py/tests/equiv_check.py --module-dir <dir with old ptcg_py.pyd> --out old.json
    python -I py/tests/equiv_check.py --module-dir py --out new.json
    python -I py/tests/equiv_check.py --compare old.json new.json

`--probe` (a build with the training extras) also calls teacher_actions(), hidden_labels() and
record_bot_moves() / bot_moves() throughout every scenario without recording their results: the
digests must still match a plain run of the old build, i.e. the extras never change the env.
"""
import argparse
import glob
import hashlib
import importlib
import json
import os
import site
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def digest(a):
    import numpy as np
    a = np.ascontiguousarray(a)
    h = hashlib.sha256()
    h.update(f"{a.dtype.str}{a.shape}".encode())
    h.update(a.tobytes())
    return h.hexdigest()[:24]


def dict_digest(d):
    return {k: digest(v) for k, v in sorted(d.items())}


SCENARIOS = [
    # name, ctor kwargs, steps, extra
    ("selfplay", dict(n_envs=256, seed=1, threads=0), 400, {}),
    ("truncate", dict(n_envs=192, seed=2, threads=3, max_tokens=40, max_actions=8, track_info=False), 300, {}),
    ("tiny", dict(n_envs=64, seed=3, threads=1, max_tokens=5, max_actions=1), 150, {}),
    ("bots", dict(n_envs=256, seed=4, threads=0, max_tokens=96, max_actions=64), 300, {"bots": True}),
    ("big", dict(n_envs=4096, seed=5, threads=0), 60, {}),
]


PROBE = False
SEARCH = False
VIEW = False
_POOLS = {}


def search_probe(env, t):
    """Exercise SearchPool (spawn / expand / observe / free / leak_test) on the env: results not recorded."""
    import numpy as np
    mod = sys.modules[type(env).__module__]
    sp = _POOLS.get(id(env))
    if sp is None:
        sp = _POOLS[id(env)] = mod.SearchPool(env, model="env" if t % 2 else "oracle")
    n = env.n_envs
    ids = list(range(t % 7, n, max(1, n // 24)))
    hs = sp.spawn(env, ids, 2, t)
    for _ in range(3):
        o = sp.observe(hs)
        live = np.nonzero(~o["terminal"] & (o["n_actions"] > 0))[0]
        if not len(live):
            break
        acts = (np.random.default_rng(t).random(len(live)) * o["n_actions"][live]).astype(np.int64)
        hs = sp.expand(hs[live], acts)
    sp.clear()
    if hasattr(sp, "set_roots"):
        # per-simulation determinization API (mode=is)
        sp.set_roots(env, ids, None if t % 3 else t)
        hs, ki = sp.sample(np.arange(len(ids), dtype=np.int64), [t * 31 + j for j in range(len(ids))])
        for _ in range(3):
            live = np.nonzero(~ki["terminal"])[0]
            if not len(live):
                break
            acts = (np.random.default_rng(t).random(len(live)) * ki["n_actions"][live]).astype(np.int64)
            ki = sp.advance(hs[live], acts)
            hs = hs[live]
        sp.observe(hs)
        sp.clear()
    if t % 50 == 0:
        sp.leak_test(env, ids[:8], 2, t, 2)


def probe(env, t):
    """Exercise the additive API (results deliberately not recorded)."""
    if SEARCH:
        search_probe(env, t)
    if VIEW:
        mod = sys.modules[type(env).__module__]
        if t == 0:
            mod.keep_final(env, True)
            mod.cards_json(env)
        for i in range(0, env.n_envs, max(1, env.n_envs // 8)):
            mod.view_json(env, i)
            mod.view_json(env, i, 1, True)
        if t % 9 == 0:
            mod.view_leak_check(env, 1, None, t)
    if not PROBE:
        return
    env.teacher_actions("heuristic" if t % 2 else "greedy:1", seed=t)
    if hasattr(env, "snapshot"):  # restarts API (read-only parts): never changes the env
        env.snapshot(list(range(0, env.n_envs, max(1, env.n_envs // 8))))
        env.cell_features()
    env.hidden_labels()
    if t % 5 == 0:
        env.bot_moves()


def run(mod, name, kw, steps, extra, decks, pool):
    import numpy as np
    rec = []
    env = mod.VecEnv(pool, decks, **kw)
    if PROBE:
        env.record_bot_moves(64)
    n = kw["n_envs"]
    rec.append(("card_table", [digest(x) for x in env.card_table()]))
    env.reset()
    if extra.get("bots"):
        env.set_bot(1, "random", list(range(0, n, 3)))
        env.set_bot(0, "heuristic", list(range(1, n, 3)))
    rng = np.random.default_rng(1234)
    obs = env.observe()
    rec.append(("obs0", dict_digest(obs)))
    nact = obs["n_actions"].copy()
    for t in range(steps):
        skip = t % 17 == 5  # step again without observing in between (action 0 is always legal)
        acts = np.zeros(n, np.int64) if skip else (rng.random(n) * nact).astype(np.int64)
        if t % 11 == 3:
            acts = acts.astype(np.int32)  # non-int64 input path
        if t % 23 == 7:
            acts = [int(x) for x in acts]  # list input path
        out = env.step(acts)
        probe(env, t)
        rec.append((f"step{t}", dict_digest(out)))
        if extra.get("bots") and t == steps // 2:
            env.set_bot(1, None, list(range(0, n, 6)))
            env.set_bot(1, "random", list(range(2, n, 3)))
        if t % 37 == 20:
            rec.append((f"leak{t}", env.leak_check(2)))
        if skip:
            nact = np.ones(n, np.int64)
            continue
        obs = env.observe()
        if t % 13 == 0:
            obs = env.observe()  # observing twice in a row must give the same arrays
        rec.append((f"obs{t}", dict_digest(obs)))
        nact = obs["n_actions"].copy()
        if t % 29 == 0:
            rec.append((f"desc{t}", [env.describe_actions(i) for i in (0, n // 2, n - 1)]))
    if extra.get("bots"):
        env.reset()
        rec.append(("obs_after_reset", dict_digest(env.observe())))
    rec.append(("stats", list(env.stats())))
    rec.append(("games", env.games_played()))
    rec.append(("deck_ids", hashlib.sha256(repr(env.deck_ids()).encode()).hexdigest()[:24]))
    rec.append(("bots", hashlib.sha256(repr(env.bots()).encode()).hexdigest()[:24]))
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module-dir")
    ap.add_argument("--out")
    ap.add_argument("--compare", nargs=2)
    ap.add_argument("--only", nargs="*")
    ap.add_argument("--probe", action="store_true")
    ap.add_argument("--search-probe", action="store_true", help="also exercise SearchPool throughout (a build with search)")
    ap.add_argument("--view-probe", action="store_true", help="also call the human-play view API (view_json, keep_final, view_leak_check) throughout")
    ap.add_argument("--root", default=ROOT, help="where data/real_cards.json and decks/real live")
    a = ap.parse_args()
    global PROBE, SEARCH, VIEW
    PROBE = a.probe
    SEARCH = a.search_probe
    VIEW = a.view_probe
    if a.compare:
        x, y = (json.load(open(p)) for p in a.compare)
        bad = 0
        for name in x:
            if name not in y:
                print(f"{name}: missing in {a.compare[1]}")
                bad += 1
                continue
            rx, ry = x[name], y[name]
            if len(rx) != len(ry):
                print(f"{name}: {len(rx)} vs {len(ry)} records")
                bad += 1
            for r1, r2 in zip(rx, ry):
                if r1 != r2:
                    print(f"{name}: first mismatch at {r1[0]}:\n  {r1[1]}\n  {r2[1]}")
                    bad += 1
                    break
            else:
                print(f"{name}: {len(rx)} records identical")
        print("IDENTICAL" if bad == 0 else f"{bad} MISMATCHES")
        sys.exit(1 if bad else 0)
    if site.getusersitepackages() not in sys.path:
        sys.path.append(site.getusersitepackages())
    sys.path.insert(0, os.path.abspath(a.module_dir))
    mod = importlib.import_module("ptcg_py")
    print("module:", mod.__file__)
    pool = os.path.join(a.root, "data", "real_cards.json")
    decks = sorted(glob.glob(os.path.join(a.root, "decks/real/**/*.txt"), recursive=True))
    res = {}
    for name, kw, steps, extra in SCENARIOS:
        if a.only and name not in a.only:
            continue
        res[name] = run(mod, name, kw, steps, extra, decks, pool)
        print(f"{name}: {len(res[name])} records, stats {res[name][-4][1]}")
    json.dump(res, open(a.out, "w"))


if __name__ == "__main__":
    main()
