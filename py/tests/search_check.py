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


class HashNet:
    """Deterministic stand-in for the policy/value net (no torch): priors and value are pseudo-random
    functions of the observed tokens, so any hidden information reaching an encoding changes the search."""

    def __call__(self, obs, rows=None):
        rows = np.arange(len(obs["tok_len"])) if rows is None else np.asarray(rows)
        A = obs["act_mask"].shape[1]
        probs = np.zeros((len(rows), A), np.float32)
        value = np.zeros(len(rows), np.float32)
        for j, r in enumerate(rows):
            tl, na = int(obs["tok_len"][r]), int(obs["n_actions"][r])
            h = hash((obs["tok_int"][r, :tl].tobytes(), obs["tok_float"][r, :tl].tobytes()))
            value[j] = (h % 10007) / 10007.0
            if na:
                lg = np.array([hash((h, obs["act_int"][r, k].tobytes())) % 1000 for k in range(na)], np.float64) / 250.0
                p = np.exp(lg - lg.max())
                probs[j, :na] = p / p.sum()
        return probs, value


def is_checks(env, sp, rng, a):
    """mode=is: (1) no leak -- root visit counts of the IS search with fixed seeds are identical when searched
    from alternative true games the root seat cannot tell apart; (2) chance after the root -- the cards a
    move draws differ across simulation seeds and are identical when a seed is replayed."""
    sys.path.insert(0, os.path.join(ROOT, "py", "python", "search"))
    from ismcts import ISPUCT

    fails = 0
    n = env.n_envs
    ids = list(range(0, n, max(1, n // a.is_envs)))[: a.is_envs]
    oracle = ptcg_py.SearchPool(env, model="oracle")
    for name, pool in (("env", sp), ("oracle", oracle)):
        s = ISPUCT(pool, HashNet(), sims=a.is_sims, leaves=2)
        bad = tot = 0
        rep_ok = untouched = True
        for rep in range(a.is_reps):
            before = env.observe()
            before = {k: v.copy() for k, v in before.items()}
            _, base = s.search(env, ids, seed=rep)
            _, again = s.search(env, ids, seed=rep)
            rep_ok &= all(np.array_equal(x, y) for x, y in zip(base["visits"], again["visits"]))
            for alt in range(3):
                _, o = s.search(env, ids, seed=rep, alt=1000 * rep + alt + 1)
                for x, y in zip(base["visits"], o["visits"]):
                    bad += not np.array_equal(x, y)
                    tot += 1
            after = env.observe()
            untouched &= all(np.array_equal(before[k], after[k]) for k in before)
            # advance the real games a little between repetitions (same moves for both pools)
            r2 = np.random.default_rng(rep)
            for _ in range(7):
                ob = env.observe()
                env.step((r2.random(n) * ob["n_actions"]).astype(np.int64))
        nontriv = sum(int((v > 0).sum() > 1) for v in base["visits"])
        print(f"IS leak test model={name}: {bad} / {tot} (env, alternative world) root visit distributions differ  "
              f"(sims={a.is_sims}; {nontriv}/{len(ids)} roots of the last rep spread visits over >1 action); "
              f"same-seed replay identical: {rep_ok}; real env observe() unchanged: {untouched}"
              + ("" if name == "env" else "  (negative control: the oracle model leaks by design, so this must be > 0)"))
        if name == "env":
            fails += bad > 0 or not rep_ok or not untouched
        else:
            fails += bad == 0
    # chance after the root
    ids = list(range(n))
    sp.clear()
    sp.set_roots(env, ids)
    S = 8
    pairs = differ = replay_bad = 0
    for e in ids:
        root = np.full(S, e, np.int64)
        h0, k0 = sp.sample(root[:1], [7])
        me = int(k0["seat"][0])
        hand0 = sorted(sp.zones(int(h0[0]))[0][me][0])
        nact = int(k0["n_actions"][0])
        sp.free(h0)
        for i in range(min(nact, 6)):
            got = []
            for rep in range(2):
                hs, _ = sp.sample(root, [101 + j for j in range(S)])
                ki = sp.advance(hs, np.full(S, i, np.int64))
                got.append([(tuple(sorted(sp.zones(int(h))[0][me][0])), sp.zones(int(h))[0]) for h in hs])
                sp.free(hs)
            replay_bad += got[0] != got[1]
            hands = [x[0] for x in got[0]]
            if all(len(hd) > len(hand0) for hd in hands):  # the move drew cards for the root seat in every world
                pairs += 1
                differ += len(set(hands)) > 1
    sp.clear()
    print(f"chance: {differ} / {pairs} drawing moves draw different cards across {S} simulation seeds; "
          f"same-seed replays differing: {replay_bad}")
    fails += replay_bad > 0 or pairs == 0 or differ == 0
    return fails


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=ROOT)
    ap.add_argument("--envs", type=int, default=128)
    ap.add_argument("--steps", type=int, default=120)
    ap.add_argument("--is-sims", type=int, default=48)
    ap.add_argument("--is-envs", type=int, default=24)
    ap.add_argument("--is-reps", type=int, default=4)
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
    fails += is_checks(env, sp, rng, a)
    print("OK" if fails == 0 else f"{fails} FAILURES")
    sys.exit(1 if fails else 0)


if __name__ == "__main__":
    main()
