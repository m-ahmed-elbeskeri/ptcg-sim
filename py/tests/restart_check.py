"""Checks of VecEnv.snapshot / restore / cell_features (Go-Explore restarts, py/src/restart.rs).

    python -I py/tests/restart_check.py [--module-dir py] [--root <repo with data/real_cards.json, decks/real>]

1. round trip (redeal=False) into the same envs: observe() rows, hidden_labels(), describe_actions(),
   cell_features() identical to before the snapshot;
2. restore into OTHER envs with redeal=True: the acting seat's observation / legal actions identical (it only
   reorders cards neither seat knows), cards conserved per player (hand exact, deck + Prizes multiset equal),
   prizes actually re-dealt in some envs, same seed -> same result;
3. leak_check() == 0 right after restores and after random play with restores mixed in every few steps;
4. restored games run to completion (done reported, no panic);
5. errors: corrupted bytes / repeated env -> ValueError; deck list changed (set_decks) -> ok False.
"""
import argparse
import glob
import importlib
import os
import site
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module-dir", default=os.path.join(ROOT, "py"))
    ap.add_argument("--root", default=ROOT)
    a = ap.parse_args()
    if site.getusersitepackages() not in sys.path:
        sys.path.append(site.getusersitepackages())
    sys.path.insert(0, os.path.abspath(a.module_dir))
    import numpy as np
    mod = importlib.import_module("ptcg_py")
    print("module:", mod.__file__)
    pool = os.path.join(a.root, "data", "real_cards.json")
    decks = sorted(glob.glob(os.path.join(a.root, "decks/real/**/*.txt"), recursive=True))
    fails = []

    def check(cond, msg):
        print(("ok   " if cond else "FAIL ") + msg)
        if not cond:
            fails.append(msg)

    N = 128
    env = mod.VecEnv(pool, decks, n_envs=N, seed=11, threads=0, max_tokens=112, max_actions=64)
    env.reset()
    env.set_bot(1, "heuristic", list(range(0, N, 4)))
    rng = np.random.default_rng(5)
    for _ in range(60):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))

    def rows(o, ids):
        return {k: np.array(v[ids]) for k, v in o.items() if k != "env"}

    def same(x, y):
        return all(np.array_equal(x[k], y[k]) for k in x)

    ids = list(range(N))
    o0 = rows(env.observe(), ids)
    h0 = {k: (np.array(v) if hasattr(v, "shape") else v) for k, v in env.hidden_labels(64).items()}
    d0 = [env.describe_actions(i) for i in ids]
    c0 = env.cell_features()
    snaps = env.snapshot(ids)
    print(f"snapshot: {len(snaps[0])} bytes each")
    o_again = rows(env.observe(), ids)
    check(same(o0, o_again), "snapshot() leaves the env unchanged")

    # 1. exact round trip
    ok = env.restore(ids, snaps, seed=1, redeal=False)
    check(all(ok), "restore(redeal=False) ok for every env")
    o1 = rows(env.observe(), ids)
    h1 = env.hidden_labels(64)
    check(same(o0, o1), "round trip: observe() rows identical")
    check(all(np.array_equal(h0[k], h1[k]) for k in h0 if hasattr(h0[k], "shape")), "round trip: hidden_labels identical (all zones exact)")
    check(d0 == [env.describe_actions(i) for i in ids], "round trip: describe_actions identical")
    check(np.array_equal(c0, env.cell_features()), "round trip: cell_features identical")
    check(env.leak_check(4) == 0, "leak_check 0 after exact restores")

    # 2. into other envs, re-dealt
    env.set_bot(1, None)  # a bot seat would move at once in a restored game whose actor is that seat
    perm = list(np.random.default_rng(3).permutation(N))
    src = perm  # env j gets the snapshot of env perm[j]
    ok = env.restore(ids, [snaps[s] for s in src], seed=77, redeal=True)
    check(all(ok), "restore(redeal=True) into other envs ok")
    o2 = env.observe()
    o2r = {k: np.array(v) for k, v in o2.items() if k != "env"}
    o0s = {k: v[src] for k, v in o0.items()}
    check(same(o0s, o2r), "redeal: acting seat's observation identical (tokens, actions, mask, seat)")
    check([d0[s] for s in src] == [env.describe_actions(i) for i in ids], "redeal: legal actions identical")
    check(np.array_equal(c0[src][:, 2:], env.cell_features()[:, 2:]), "redeal: cell_features identical (except deck ids, shared deck list)")
    h2 = env.hidden_labels(64)

    def ms(h, names, i):
        c = {}
        for nm in names:
            for x, n in zip(h[nm + "_ids"][i], h[nm + "_cnt"][i]):
                if x:
                    c[int(x)] = c.get(int(x), 0) + int(n)
        return c

    cons = hand = True
    changed = 0
    for j, s in enumerate(src):
        cons &= ms(h2, ["my_deck", "my_prize"], j) == ms(h0, ["my_deck", "my_prize"], s)
        cons &= ms(h2, ["opp_deck", "opp_prize"], j) == ms(h0, ["opp_deck", "opp_prize"], s)
        hand &= ms(h2, ["opp_hand"], j) == ms(h0, ["opp_hand"], s)
        changed += ms(h2, ["my_prize"], j) != ms(h0, ["my_prize"], s) or ms(h2, ["opp_prize"], j) != ms(h0, ["opp_prize"], s)
    check(cons, "redeal: deck + Prizes multiset conserved per player")
    check(hand, "redeal: hands unchanged")
    check(changed > N // 4, f"redeal: Prize contents re-dealt in {changed}/{N} envs")
    check(env.leak_check(4) == 0, "leak_check 0 after re-dealt restores")
    # same seed -> same deal
    env.restore(ids, [snaps[s] for s in src], seed=77, redeal=True)
    h3 = env.hidden_labels(64)
    check(all(np.array_equal(h2[k], h3[k]) for k in h2 if hasattr(h2[k], "shape")), "redeal deterministic in seed")
    env.restore(ids, [snaps[s] for s in src], seed=78, redeal=True)
    h4 = env.hidden_labels(64)
    check(not all(np.array_equal(h2[k], h4[k]) for k in h2 if hasattr(h2[k], "shape")), "another seed -> another deal")

    # 3 + 4. play with restores mixed in: every restored game must finish
    env.set_bot(1, "heuristic", list(range(0, N, 4)))  # restored games then also start on a bot's move
    live = {}  # env -> restored game still running
    finished = restored = leaks = 0
    pool_snaps = list(snaps)
    for t in range(1500):
        o = env.observe()
        out = env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
        done = np.nonzero(out["done"])[0]
        for i in done.tolist():
            if live.pop(i, False):
                finished += 1
        if t % 5 == 0:
            pool_snaps[t % N] = env.snapshot([int(t % N)])[0]
        if len(done) and t < 1000:
            r = done[: max(1, len(done) // 2)]
            ok = env.restore([int(i) for i in r], [pool_snaps[int(x)] for x in rng.integers(0, N, len(r))], seed=t)
            for i, k in zip(r.tolist(), ok):
                if k:
                    live[i] = True
                    restored += 1
        if t % 97 == 0:
            leaks += env.leak_check(2)
    check(restored > 100, f"{restored} games restored during play")
    check(finished >= restored - len(live) and len(live) == 0, f"restored games finished: {finished}/{restored} (still running {len(live)})")
    check(leaks == 0, f"leak_check during play with restores: {leaks}")

    # 5. errors
    bad = bytearray(snaps[0])
    bad[-1] ^= 1
    try:
        env.restore([0], [bytes(bad)])
        check(False, "corrupted bytes rejected")
    except ValueError:
        check(True, "corrupted bytes rejected")
    try:
        env.restore([0], [b"xyz"])
        check(False, "short bytes rejected")
    except ValueError:
        check(True, "short bytes rejected")
    try:
        env.restore([1, 1], [snaps[0], snaps[1]])
        check(False, "repeated env rejected")
    except ValueError:
        check(True, "repeated env rejected")
    ed = mod.env_decks(env)
    mod.set_decks(env, list(reversed(ed)), strict=False)
    ok = env.restore([0, 1], snaps[:2])
    check(ok == [False, False] or len(set(map(tuple, ed))) == 1, "deck list changed -> restore returns False (env untouched)")
    print("ALL OK" if not fails else f"{len(fails)} FAILED: {fails}")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
