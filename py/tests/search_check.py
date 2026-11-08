"""SearchPool checks: no-leak (copies are a function of the acting seat's view + seed) and API smoke tests.

    python -I py/tests/search_check.py [--root <dir with data/real_cards.json and decks/real>]

leak_test draws alternative "true" games the acting seat cannot tell apart from the real one (opponent's
hidden cards re-sampled from the opponent model -- a different hidden decklist --, own unknown cards
re-dealt) and checks that copies spawned from them with the same seed are identical to copies spawned from
the real game (hidden zones of both seats, sampled lists, game RNG, the acting seat's tokens).
"""
import argparse
import glob
import os
import site
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "py"))
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402
import ptcg_py  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=ROOT)
    ap.add_argument("--envs", type=int, default=128)
    ap.add_argument("--steps", type=int, default=120)
    a = ap.parse_args()
    decks = sorted(glob.glob(os.path.join(a.root, "decks", "real", "**", "*.txt"), recursive=True))
    pool = os.path.join(a.root, "data", "real_cards.json")
    n = a.envs
    env = ptcg_py.VecEnv(pool, decks, n_envs=n, seed=3, max_tokens=112, max_actions=64)
    env.reset()
    rng = np.random.default_rng(0)
    fails = 0
    pools = {m: ptcg_py.SearchPool(env, model=m) for m in ("env", "oracle")}
    res = {m: [0, 0] for m in pools}
    for t in range(a.steps):
        o = env.observe()
        if t % 10 == 0:
            for m, sp in pools.items():
                b, k = sp.leak_test(env, list(range(n)), 2, t, 2)
                res[m][0] += b
                res[m][1] += k
        env.step((rng.random(n) * o["n_actions"]).astype(np.int64))
    for m, (b, k) in res.items():
        print(f"leak_test model={m}: {b} / {k} (env, alternative world) pairs differ"
              + ("" if m == "env" else "  (informational: 'oracle' = Game::determinize, which re-deals the opponent's TRUE cards and is a leak by design)"))
        fails += m == "env" and b > 0
    # smoke: spawn / observe / expand / free, terminal handling, real env untouched
    sp = pools["env"]
    before = {k: v.copy() for k, v in env.observe().items()}
    hs = sp.spawn(env, list(range(8)), 3, 5)
    o = sp.observe(hs)
    assert (o["seat"].reshape(8, 3) == before["seat"][:8, None]).all()
    assert (o["n_actions"].reshape(8, 3) == before["n_actions"][:8, None]).all(), "root legal counts differ across determinizations"
    # the acting seat's own root tokens equal the real env's (determinization changes only what it can't see)
    for i in range(8):
        for j in range(3):
            r = i * 3 + j
            tl = before["tok_len"][i]
            assert o["tok_len"][r] == tl and (o["tok_int"][r, :tl] == before["tok_int"][i, :tl]).all()
            assert np.array_equal(o["tok_float"][r, :tl], before["tok_float"][i, :tl])
            na = before["n_actions"][i]
            assert (o["act_int"][r, :na] == before["act_int"][i, :na]).all()
    steps = 0
    while len(hs) and steps < 3000:
        o = sp.observe(hs)
        live = ~o["terminal"]
        assert (o["n_actions"][live] > 0).all()
        sp.free(hs[~live])
        hs = hs[live]
        if not len(hs):
            break
        new = sp.expand(hs, (rng.random(len(hs)) * o["n_actions"][live]).astype(np.int64))
        sp.free(hs)
        hs = new
        steps += 1
    print(f"random playout of 24 copies to the end: {steps} expand rounds, {len(sp)} copies left")
    after = env.observe()
    same = all(np.array_equal(before[k], after[k]) for k in before)
    print("real env observe() unchanged by search:", same)
    fails += not same
    print("OK" if fails == 0 else f"{fails} FAILURES")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
