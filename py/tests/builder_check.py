"""Checks of the deck-builder bindings (py/src/builder_api.rs): legality of generated decks, scheduled matches
(every match played once, with the requested decks, reproducible from its seed), surrogate and Nash.

    python -I py/tests/builder_check.py [pool.json] [deck_dir]
"""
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

pool = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "data", "real_cards.json")
ddir = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "decks", "real")
paths = sorted(glob.glob(os.path.join(ddir, "**", "*.txt"), recursive=True))
dt = ptcg_py.DeckTools(pool)
ok = True


def check(cond, msg):
    global ok
    print(("ok   " if cond else "FAIL ") + msg)
    ok &= bool(cond)


human = [dt.load(p) for p in paths[:20]]
gen = [dt.random_deck(k) for k in range(50)]
sea = dt.searchable()
pokes = [i for i in range(dt.n_cards) if sea[i] and dt.card_info(i)["pokemon"] and dt.card_info(i)["n_attacks"] > 0]
seeded = [d for d in (dt.seeded_deck(pokes[(k * 37) % len(pokes)], k) for k in range(100)) if d is not None]
mut = [dt.mutate(human[k % 20] if k % 2 else gen[k % 50], k) for k in range(1000)]
cx = [dt.crossover(human[k % 20], gen[k % 50], k) for k in range(300)]
for name, ds in [("random", gen), ("seeded", seeded), ("mutants", mut), ("crossovers", cx)]:
    bad = [dt.validate(d) for d in ds if dt.validate(d) is not None]
    check(not bad and all(len(d) == 60 for d in ds), f"{len(ds)} {name} decks legal ({bad[:2]})")
check(len(seeded) >= 80, f"seeded_deck succeeds for most attackers ({len(seeded)}/100)")
used = {c for d in mut + gen + seeded for c in d}
check(all(sea[c] or any(c in h for h in human) for c in used), "generated decks only add searchable cards")
check(dt.validate(human[0][:59]) is not None, "59-card deck rejected")
check(dt.mutate(human[0], 5) == dt.mutate(human[0], 5), "mutate is deterministic per seed")

env = ptcg_py.VecEnv(pool, paths[:1], n_envs=16, seed=0, max_tokens=112, max_actions=64)
decks = human[:3] + gen[:3]
ptcg_py.set_decks(env, decks)
check(len(ptcg_py.env_decks(env)) == 6, "set_decks")


def play(matches):
    ptcg_py.schedule(env, matches)
    res, seen = {}, {}
    mids = np.asarray(ptcg_py.match_ids(env))
    for i, m in enumerate(mids):
        if m >= 0:
            seen[int(m)] = env.deck_ids()[i]
    while len(res) < len(matches):
        env.observe()
        out = env.step(np.zeros(env.n_envs, np.int64))
        for i in np.nonzero(out["done"] & (mids >= 0))[0]:
            res[int(mids[i])] = (int(out["winner"][i]), int(out["turns"][i]))
        mids = np.asarray(ptcg_py.match_ids(env))
        for i, m in enumerate(mids):
            if m >= 0 and int(m) not in seen:
                seen[int(m)] = env.deck_ids()[i]
    ptcg_py.unschedule(env)
    return res, seen


ms = [(k, k % 6, (k * 5 + 1) % 6, 1000 + k) for k in range(60)]
r1, seen = play(ms)
check(len(r1) == 60, "every scheduled match reported once")
check(all(seen[k] == (a, b) for k, a, b, _ in ms), "matches play the requested decks per seat")
r2, _ = play(list(reversed(ms)))
check(r1 == r2, "a match's result depends only on (decks, seed) (same moves)")
check(all(m < 0 for m in ptcg_py.match_ids(env)) or ptcg_py.pending(env) == 0, "queue drained")

sur = ptcg_py.Surrogate(dt.n_cards)
c0, c1 = dt.counts(human[0]), dt.counts(gen[0])
for k in range(300):
    sur.add(dt.counts(dt.mutate(human[0], k)), [c1], [0.9], 4)
    sur.add(dt.counts(dt.mutate(gen[0], k)), [c0], [0.1], 4)
sur.train(4)
p = sur.predict([c0, c1], [c1], [1.0])
check(sur.trained and p[0][0] > p[1][0], f"surrogate learns a simple ranking {p}")
eq = ptcg_py.nash([[0.5, 0.8, 0.3], [0.2, 0.5, 0.7], [0.7, 0.3, 0.5]])
check(abs(sum(eq) - 1) < 1e-6 and min(eq) > 0.1, f"nash of a cycle is mixed {np.round(eq, 2)}")
print("ALL OK" if ok else "FAILURES")
sys.exit(0 if ok else 1)
