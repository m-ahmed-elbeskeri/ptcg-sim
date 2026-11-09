"""Checks for the vast_next training features (no GPU needed, ~1 min):

    python -I py/tests/next_run_check.py

1. adaptive bot shares (league.adaptive_bots) move with fake win records; off = the old weights and RNG draws
2. env.deck_weights: the dealt deck counts of both seats follow the weights
3. ppo.Dealer: a fixed rule (exploit.py) puts only matching decks on the restricted seat, for both seat modes,
   over many finished games; League.deck_rule() rules (main-side exploiters) likewise; no fallback deals
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "python", "train"))
import envutil  # noqa: E402,F401

import numpy as np  # noqa: E402

from envutil import make_env, match_decks  # noqa: E402
from league import BOT, EXP_BASE, SELF, SNAP, League  # noqa: E402
from ppo import Dealer  # noqa: E402

ok = True


def check(cond, msg):
    global ok
    print(("OK   " if cond else "FAIL ") + msg)
    ok &= bool(cond)


# ---------------------------------------------------------------------------- 1. adaptive bots
base = {"self": 0.4, "snapshots": 0.2, "bots": {"heuristic": 0.06, "greedy:1": 0.05, "greedy:2": 0.10, "random": 0.02}, "seed": 3}
old = League(dict(base))
new = League(dict(base, adaptive_bots={"pow": 2.0, "floor": 0.02, "ref": 0.5}))
check(old.adaptive is None, "adaptive_bots absent -> off")
old.snaps[0] = new.snaps[0] = {"state": {}, "update": 0}
# no records yet: p = 0.5 -> full weights, identical draws
a = old.sample(5000)
b = new.sample(5000)
check(all((x == y).all() for x, y in zip(a[:3], b[:3])), "no records: adaptive sampling == old sampling (same draws)")
s0 = new.shares()
check(abs(s0["bot:greedy:2"] - 0.10 / 0.83) < 1e-9, f"no records: greedy:2 share {s0['bot:greedy:2']:.3f} = base")
for lab, wins in (("bot:random", 1.0), ("bot:heuristic", 0.9), ("bot:greedy:1", 0.6), ("bot:greedy:2", 0.4)):
    r = new.rec[lab]
    r.w, r.n = 400 * wins, 400.0  # fake decayed record with win rate `wins`
for lab in ("bot:random", "bot:heuristic", "bot:greedy:1", "bot:greedy:2"):
    print(f"     {lab:14s} p={new.rec[lab].p:.2f}")
s1 = new.shares()
print("     shares:", {k: round(v, 4) for k, v in s1.items()})
check(abs(sum(s1.values()) - 1) < 1e-9, "shares sum to 1")
check(abs(s1["bot:random"] - 0.02) < 1e-9, "random (p~1) held at the 0.02 floor (its base weight)")
check(abs(s1["bot:heuristic"] - 0.02) < 1e-6, f"heuristic (p~0.9) -> floor 0.02 (got {s1['bot:heuristic']:.4f})")
check(0.02 < s1["bot:greedy:1"] < 0.05 / 0.83, f"greedy:1 (p~0.6) shrinks to {s1['bot:greedy:1']:.4f}")
check(abs(s1["bot:greedy:2"] - 0.10 / 0.83) < 1e-9, "greedy:2 (p<0.5) keeps its full weight")
check(s1["self"] > s0["self"] and s1["snap"] > s0["snap"], "freed share went to self-play and snapshots")
check(abs(s1["self"] / s1["snap"] - 2.0) < 1e-9, "freed share split self:snap = 2:1 like their base weights")
k, _, _, names = new.sample(20000)
emp = np.mean(k == BOT)
want = sum(v for kk, v in s1.items() if kk.startswith("bot:"))
check(abs(emp - want) < 0.01, f"sampled bot share {emp:.3f} ~ {want:.3f}")
# a bot the learner starts losing to regains weight
r = new.rec["bot:heuristic"]
for _ in range(1500):
    r.add(0.0)
check(new.shares()["bot:heuristic"] > s1["bot:heuristic"], "losing to a bot again restores its share")
st = new.state_dict()
re = League(dict(base, adaptive_bots={"pow": 2.0, "floor": 0.02}))
re.snaps[0] = {"state": {}, "update": 0}
re.load_state_dict(dict(st, snaps=[(0, {"state": {}, "update": 0})]))
check(abs(re.shares()["bot:heuristic"] - new.shares()["bot:heuristic"]) < 1e-12, "shares survive state_dict / load_state_dict")

# ---------------------------------------------------------------------------- 2. deck weights
W = {"*Crustle*": 5, "*Rocket_s_Honchkrow*": 5, "*Rocket_s_Mewtwo*": 5, "*Slowking*": 4, "*Talonflame*": 3, "decks/real/jp*/*": 2}
env0 = make_env({"n_envs": 512, "threads": 4}, seed=1)
env1 = make_env({"n_envs": 512, "threads": 4, "deck_weights": W}, seed=1)


def tally(env, pats, rounds=12):
    paths = env.deck_paths
    cat = {p: set(match_decks(paths, [p])) for p in pats}
    cnt = {p: [0, 0] for p in pats}
    n = 0
    for _ in range(rounds):
        env.reset()
        for d0, d1 in env.deck_ids():
            n += 1
            for p in pats:
                cnt[p][0] += d0 in cat[p]
                cnt[p][1] += d1 in cat[p]
    return {p: (c[0] / n, c[1] / n) for p, c in cnt.items()}


pats = ["*Crustle*", "*Slowking*", "*Rocket_s_Honchkrow*", "*Rocket_s_Mewtwo*", "decks/real/jp*/*", "*Dragapult*"]
t0, t1 = tally(env0, pats), tally(env1, pats)
print(f"     {env0.n_decks} -> {env1.n_decks} dealing slots; deal share seat0/seat1 (6144 games each):")
for p in pats:
    r = (t1[p][0] + t1[p][1]) / max(1e-9, t0[p][0] + t0[p][1])
    print(f"     {p:22s} before {t0[p][0]:.3f}/{t0[p][1]:.3f}  after {t1[p][0]:.3f}/{t1[p][1]:.3f}  x{r:.2f}")
check((t1["*Crustle*"][0] + t1["*Crustle*"][1]) / (t0["*Crustle*"][0] + t0["*Crustle*"][1]) > 2.5, "Crustle dealt ~3x as often (both seats)")
check(t1["*Crustle*"][0] > 2 * t0["*Crustle*"][0] and t1["*Crustle*"][1] > 2 * t0["*Crustle*"][1], "... on each seat")
check(0.14 < (t1["decks/real/jp*/*"][0] + t1["decks/real/jp*/*"][1]) / 2 < 0.21, "JP lists ~17% of deals")
del env0

# ---------------------------------------------------------------------------- 3. Dealer
rng = np.random.default_rng(0)


def play(env, dealer, league, steps, check_fn):
    """Mini Runner loop with random legal actions; check_fn(i, kind, arg, seat, d0, d1) on every new game."""
    opp = {"kind": np.zeros(env.n_envs, np.int64), "arg": np.full(env.n_envs, -1), "seat": np.full(env.n_envs, -1)}
    dealer.start()
    ids = np.arange(env.n_envs)
    bad = games = 0
    for t in range(steps):
        if len(ids):
            k, a, s = dealer.assign(ids)
            opp["kind"][ids], opp["arg"][ids], opp["seat"][ids] = k, a, s
            dids = env.deck_ids()
            for j, i in enumerate(ids):
                games += 1
                bad += not check_fn(int(i), int(k[j]), int(a[j]), int(s[j]), *dids[i])
        obs = env.observe()
        act = (rng.random(env.n_envs) * obs["n_actions"]).astype(np.int64)
        dealer.topup()
        out = env.step(act)
        ids = np.nonzero(out["done"])[0]
    return games, bad


env = env1
paths = env.deck_paths
crustle = set(match_decks(paths, ["*Crustle*"]))
pilot = set(match_decks(paths, ["*Slowking*", "*Rocket_s_Honchkrow*", "*Rocket_s_Mewtwo*"]))
# exploit.py, seat exploiter: the learner (exploiter) seat = 1 - opponent seat holds Crustle
lg = League({"self": 0.0, "snapshots": 1.0, "bots": {}, "max_snapshots": 1, "seed": 5})
lg.snaps[0] = {"state": {}, "update": 0}
d = Dealer(env, lg, fixed={"seat": "learner", "include": ["*Crustle*"]}, ahead=64, seed=1)
g, bad = play(env, d, lg, 400, lambda i, k, a, s, d0, d1: (d1 if s == 0 else d0) in crustle)
check(g > 512 + 50 and bad == 0 and d.fallback == 0, f"exploiter-seat rule: {g} games, learner seat always Crustle ({bad} bad, {d.fallback} fallback)")
d = Dealer(env, lg, fixed={"seat": "opponent", "include": ["*Slowking*", "*Rocket_s_Honchkrow*", "*Rocket_s_Mewtwo*"]}, ahead=64, seed=2)
seen_other = [0]


def chk_pilot(i, k, a, s, d0, d1):
    other = d1 if s == 0 else d0
    seen_other[0] += other not in pilot
    return (d0 if s == 0 else d1) in pilot


g, bad = play(env, d, lg, 400, chk_pilot)
check(g > 512 + 50 and bad == 0, f"main-seat rule: {g} games, the frozen main's seat always Slowking/Honchkrow/Mewtwo ({bad} bad)")
check(seen_other[0] > 0.7 * g, f"... while the other seat draws from the whole pool ({seen_other[0]}/{g} non-pilot decks)")
# main side: league exploiters with deck_rule meta (+ self / snapshot / bot games unrestricted)
ml = League({"self": 0.3, "snapshots": 0.2, "bots": {"heuristic": 0.1}, "seed": 9,
             "exploiters": {"dir": HERE, "weight": 0.4, "max": 9}})
ml.snaps[0] = {"state": {}, "update": 0}
ml.exps[EXP_BASE] = {"state": {}, "file": "c.pt", "meta": {"deck_rule": {"seat": "exploiter", "include": ["*Crustle*"], "tag": "crustle"}}}
ml.exps[EXP_BASE + 1] = {"state": {}, "file": "p.pt", "meta": {"deck_rule": {"seat": "main", "include": ["*Slowking*", "*Rocket_s_Honchkrow*", "*Rocket_s_Mewtwo*"], "tag": "pilot"}}}
ml.exps[EXP_BASE + 2] = {"state": {}, "file": "m.pt", "meta": {}}
cnt = {"crustle": 0, "pilot": 0, "plain": 0, "self": 0}


def chk_main(i, k, a, s, d0, d1):
    if k == SNAP and a == EXP_BASE:
        cnt["crustle"] += 1
        return (d0 if s == 0 else d1) in crustle  # the exploiter's own seat
    if k == SNAP and a == EXP_BASE + 1:
        cnt["pilot"] += 1
        return (d1 if s == 0 else d0) in pilot  # the learner's seat
    cnt["self" if k == SELF else "plain"] += 1
    return True


d = Dealer(env, ml, rule_fn=ml.deck_rule, ahead=64, seed=3)
g, bad = play(env, d, ml, 400, chk_main)
check(bad == 0 and cnt["crustle"] > 20 and cnt["pilot"] > 20, f"main-side deck rules honoured: {cnt}, {bad} bad, {d.fallback} fallback")
print("ALL OK" if ok else "SOME CHECKS FAILED")
sys.exit(0 if ok else 1)
