"""Checks for the additive training API of ptcg_py: teacher_actions, record_bot_moves / bot_moves,
hidden_labels, resign / adjudicate. Exits non-zero on a failure.

    python -I py/tests/extras_check.py [--module-dir py] [--envs 256] [--steps 300]

- hidden_labels vs the engine's true zones, through what the seats themselves observe:
  my_deck + my_prize == my DECKLIST "still in deck or Prizes" counts (exact); zone sizes == the
  PLAYER / HIDDEN token counts; the opponent's known hand cards are in opp_hand; opp_list == the
  opponent's own DECKLIST tokens; and across a hand-over A -> B between consecutive steps (self-play),
  B's hand + B's remaining cards == opp_hand + opp_deck + opp_prize as A's labels gave them, with
  B's hand containing opp_hand (cards only moved by draws) in nearly every case.
- teacher_actions: valid indices, deterministic per seed, does not change observe()/step() results,
  timing per call; playing teacher_actions("heuristic") against the heuristic bot scores ~50%.
- bot_moves: the first recorded row of a bot equals the observation observe() gave that seat just
  before set_bot() handed it over (exact), indices valid, seat = bot seat.
- resign / adjudicate: done flags, winners, rewards summing to 1, fresh games afterwards.
"""
import argparse
import glob
import os
import site
import sys
import time
from collections import Counter

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
FAIL = []


def check(cond, msg):
    print(("ok   " if cond else "FAIL ") + msg)
    if not cond:
        FAIL.append(msg)


def tok_counter(ti, tf, n, kind, zone, owner, field=0):
    c = Counter()
    for k in range(n):
        if ti[k, 0] == kind and ti[k, 2] == zone and ti[k, 3] == owner:
            c[int(ti[k, 1])] += int(round(tf[k, field] * 4))
    return c


def lab_counter(lab, name, i):
    ids, cnt = lab[name + "_ids"][i], lab[name + "_cnt"][i]
    return Counter({int(a): int(b) for a, b in zip(ids, cnt) if a > 0})


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--module-dir", default=os.path.join(ROOT, "py"))
    ap.add_argument("--envs", type=int, default=256)
    ap.add_argument("--steps", type=int, default=300)
    a = ap.parse_args()
    if site.getusersitepackages() not in sys.path:
        sys.path.append(site.getusersitepackages())
    sys.path.insert(0, os.path.abspath(a.module_dir))
    import numpy as np
    import ptcg_py

    L = ptcg_py.layout()
    K, Z = L["kinds"], L["zones"]
    pool = os.path.join(ROOT, "data", "real_cards.json")
    decks = sorted(glob.glob(os.path.join(ROOT, "decks/real/**/*.txt"), recursive=True))
    N = a.envs
    rng = np.random.default_rng(0)

    # ------------------------------------------------------------ hidden labels (self-play)
    env = ptcg_py.VecEnv(pool, decks, n_envs=N, seed=11, max_tokens=256, max_actions=128)
    env.reset()
    bad = {"own": 0, "sizes": 0, "known": 0, "list": 0, "trunc": 0}
    hand_over = {"n": 0, "mass": 0, "subset": 0}
    rows = 0
    last_list = {}  # (env, seat) -> Counter of its DECKLIST copies (in the current game)
    prev = None
    for t in range(a.steps):
        obs = {k: v.copy() for k, v in env.observe().items()}
        lab = env.hidden_labels()
        bad["trunc"] += lab["truncated"]
        check_rows = range(N) if t % 10 == 0 else rng.choice(N, 16, replace=False)
        for i in range(N):
            ti, tf, n = obs["tok_int"][i], obs["tok_float"][i], obs["tok_len"][i]
            s = obs["seat"][i]
            assert lab["seat"][i] == s
            last_list[(i, s)] = tok_counter(ti, tf, n, K["decklist"], Z["decklist"], 0, 0)
            if prev is not None and not prev["done"][i] and prev["seat"][i] != s:
                # hand-over A -> B: compare B's own view with A's labels of B
                pl, hand = prev["lab"], tok_counter(ti, tf, n, K["card"], Z["hand"], 0)
                rem = tok_counter(ti, tf, n, K["decklist"], Z["decklist"], 0, 1)
                before = lab_counter(pl, "opp_hand", i) + lab_counter(pl, "opp_deck", i) + lab_counter(pl, "opp_prize", i)
                hand_over["n"] += 1
                hand_over["mass"] += (hand + rem) == before
                hand_over["subset"] += not (lab_counter(pl, "opp_hand", i) - hand)
        for i in check_rows:
            rows += 1
            ti, tf, n = obs["tok_int"][i], obs["tok_float"][i], obs["tok_len"][i]
            s = obs["seat"][i]
            own = lab_counter(lab, "my_deck", i) + lab_counter(lab, "my_prize", i)
            if own != tok_counter(ti, tf, n, K["decklist"], Z["decklist"], 0, 1):
                bad["own"] += 1
            pm = [k for k in range(n) if ti[k, 0] == K["player"] and ti[k, 3] == 0][0]
            po = [k for k in range(n) if ti[k, 0] == K["player"] and ti[k, 3] == 1][0]
            hid = {(ti[k, 2], ti[k, 3]): int(round(tf[k, 0] * 10)) for k in range(n) if ti[k, 0] == K["hidden"]}
            known = tok_counter(ti, tf, n, K["card"], Z["hand_known"], 1)
            ok = (
                lab["my_prize_n"][i] == round(tf[pm, 0] * 6)
                and lab["opp_prize_n"][i] == round(tf[po, 0] * 6)
                and lab["opp_prize_n"][i] == hid[(Z["prizes"], 1)]
                and lab["opp_deck_n"][i] == hid[(Z["deck"], 1)]
                and lab["opp_hand_n"][i] == round(tf[po, 1] * 10)
                and lab["my_deck_n"][i] == round(tf[pm, 2] * 30)
                and lab["opp_list_n"][i] == 60
            )
            bad["sizes"] += not ok
            bad["known"] += bool(known - lab_counter(lab, "opp_hand", i))
            ol = last_list.get((i, 1 - s))
            if ol is not None and ol != lab_counter(lab, "opp_list", i):
                bad["list"] += 1
        acts = (rng.random(N) * obs["n_actions"]).astype(np.int64)
        out = env.step(acts)
        for i in np.nonzero(out["done"])[0]:
            last_list.pop((i, 0), None)
            last_list.pop((i, 1), None)
        prev = {"lab": lab, "seat": obs["seat"], "done": out["done"]}
    print(f"hidden_labels: {rows} rows checked, {hand_over['n']} hand-overs")
    for k, v in bad.items():
        check(v == 0, f"hidden_labels {k}: {v} mismatches")
    check(hand_over["mass"] >= 0.95 * hand_over["n"], f"hand-over: B's hand + remaining == A's opp_hand + opp_deck + opp_prize in {hand_over['mass']}/{hand_over['n']} (>= 95%; A's effects can discard B's cards)")
    print(f"     hand-over: opp_hand contained in B's next hand in {hand_over['subset']}/{hand_over['n']} (the rest: hand disruption between the two observations)")
    check(hand_over["subset"] >= 0.95 * hand_over["n"], "hand-over subset rate >= 95%")
    del env

    # ------------------------------------------------------------ teacher_actions: validity / no side effects
    mk = lambda: ptcg_py.VecEnv(pool, decks, n_envs=N, seed=21, max_tokens=112, max_actions=64)
    e1, e2 = mk(), mk()
    e1.reset()
    e2.reset()
    e1.set_bot(1, "heuristic", list(range(0, N, 2)))
    e2.set_bot(1, "heuristic", list(range(0, N, 2)))
    same = True
    valid = True
    for t in range(60):
        o1 = e1.observe()
        ta = e1.teacher_actions("greedy:1", seed=t)
        tb = e1.teacher_actions("greedy:1", seed=t)
        lab = e1.hidden_labels()  # noqa: F841 (must not disturb anything either)
        valid &= bool(((ta >= 0) & (ta < o1["n_actions"])).all()) and bool((ta == tb).all())
        h = {k: v.copy() for k, v in o1.items()}
        o2 = e2.observe()
        same &= all(np.array_equal(h[k], o2[k]) for k in h)
        acts = (rng.random(N) * h["n_actions"]).astype(np.int64)
        r1, r2 = e1.step(acts), e2.step(acts)
        same &= all(np.array_equal(r1[k], r2[k]) for k in r1)
    check(valid, "teacher_actions: indices in [0, n_actions), deterministic per seed")
    check(same, "teacher_actions / hidden_labels leave observe() and step() unchanged")

    # timing
    o = e1.observe()
    print(f"teacher_actions cost at N = {N} (acting rows; mean legal actions {o['n_actions'].mean():.1f}):")
    for kind in ["random", "heuristic", "greedy:1", "greedy:2", "mcts:50", "mcts:200"]:
        reps = 3 if kind.startswith("mcts") else 10
        ts = []
        for r in range(reps):
            e1.step(e1.teacher_actions("heuristic", seed=1000 + r))  # move to varied states
            e1.observe()
            t0 = time.perf_counter()
            e1.teacher_actions(kind, seed=r)
            ts.append(time.perf_counter() - t0)
        ms = 1000 * float(np.median(ts))
        print(f"     {kind:<10} {ms:9.2f} ms / call   {1000 * ms / N:8.1f} us / env")
    del e1, e2

    # ------------------------------------------------------------ heuristic teacher vs heuristic bot ~ 50%
    env = ptcg_py.VecEnv(pool, decks, n_envs=N, seed=31, max_tokens=112, max_actions=64)
    env.reset()
    env.set_bot(1, "heuristic", list(range(0, N, 2)))
    env.set_bot(0, "heuristic", list(range(1, N, 2)))
    learner = np.where(np.arange(N) % 2 == 0, 0, 1)
    w = g = 0
    t = 0
    while g < 400 and t < 4000:
        env.observe()
        out = env.step(env.teacher_actions("heuristic", seed=t))
        t += 1
        for i in np.nonzero(out["done"])[0]:
            g += 1
            w += 0.5 if out["winner"][i] == 2 else float(out["winner"][i] == learner[i])
    p = w / max(g, 1)
    print(f"teacher heuristic vs heuristic bot: {p:.3f} over {g} games")
    check(0.40 <= p <= 0.60, "heuristic teacher scores ~50% vs the heuristic bot")
    del env

    # ------------------------------------------------------------ bot_moves
    env = ptcg_py.VecEnv(pool, decks, n_envs=N, seed=41, max_tokens=112, max_actions=64)
    env.reset()
    for _ in range(7):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
    o = {k: v.copy() for k, v in env.observe().items()}
    s0 = np.nonzero(o["seat"] == 0)[0]
    env.record_bot_moves(1000)
    env.set_bot(0, "heuristic", [int(i) for i in s0])
    bm = env.bot_moves()
    first = {}
    for r in range(len(bm["env"])):
        first.setdefault(int(bm["env"][r]), r)
    exact = all(
        bm["tok_len"][first[i]] == o["tok_len"][i]
        and all(np.array_equal(bm[k][first[i]], o[k][i]) for k in ("tok_int", "tok_float", "act_int", "act_float", "act_mask", "n_actions"))
        for i in s0
    )
    check(len(first) == len(s0) and exact, f"bot_moves: first recorded row == the seat's observe() row ({len(s0)} envs)")
    m = 0
    okr = True
    for t in range(40):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
        bm = env.bot_moves()
        m += len(bm["env"])
        okr &= bool(((bm["action"] >= 0) & (bm["action"] < bm["n_actions"])).all()) and bool((bm["seat"] == 0).all()) and bool((bm["bot"] == 1).all())
        okr &= set(bm["env"].tolist()) <= set(s0.tolist())
    check(okr and m > 0, f"bot_moves: {m} rows over 40 steps, valid indices / seats / kinds")
    print(f"     dropped: {bm['dropped']}")
    env.record_bot_moves(0)
    del env

    # ------------------------------------------------------------ resign / adjudicate
    env = ptcg_py.VecEnv(pool, decks, n_envs=N, seed=51, max_tokens=112, max_actions=64)
    env.reset()
    env.set_bot(1, "heuristic", list(range(0, N, 4)))
    for _ in range(30):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
    o = {k: v.copy() for k, v in env.observe().items()}
    ids = list(range(0, N, 3))
    g0 = env.games_played()
    r = env.resign(ids)
    okd = bool(r["done"][ids].all()) and int(r["done"].sum()) == len(ids)
    okw = all(r["winner"][i] == 1 - o["seat"][i] for i in ids)
    okr = np.allclose(r["reward"][ids].sum(1), 1) and np.allclose(r["reward"][[i for i in range(N) if i not in ids]], 0)
    okr &= all(r["reward"][i, 1 - o["seat"][i]] == 1 for i in ids)
    check(okd and okw and okr and env.games_played() == g0 + len(ids), "resign: done / winner = other seat / rewards / games counter")
    o2 = env.observe()
    check(all(o2["tok_float"][i, 0, 0] <= 2 / 50 for i in ids), "resign: listed envs restarted (turn <= 2)")
    r = env.resign([1, 2], seats=[0, 1])
    check(r["winner"][1] == 1 and r["winner"][2] == 0, "resign with explicit seats")
    for _ in range(40):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
    r = env.adjudicate(list(range(N)))
    check(bool(r["done"].all()) and np.allclose(r["reward"].sum(1), 1) and set(np.unique(r["winner"])) <= {0, 1, 2}, "adjudicate: all done, rewards sum to 1")
    print(f"     adjudicate winners: {np.bincount(r['winner'], minlength=3).tolist()} (seat 0 / seat 1 / draw)")
    for _ in range(20):
        o = env.observe()
        env.step((rng.random(N) * o["n_actions"]).astype(np.int64))
    r = env.adjudicate(list(range(0, N, 2)), soft=True)
    sel = list(range(0, N, 2))
    check(np.allclose(r["reward"][sel].sum(1), 1, atol=1e-5) and bool(((r["reward"][sel] > 0) & (r["reward"][sel] < 1)).any()), "adjudicate soft: rewards in (0, 1) summing to 1")
    r = env.adjudicate([0], margin=1e9)
    check(r["winner"][0] == 2 and np.allclose(r["reward"][0], 0.5), "adjudicate with a huge margin = draw")
    leak = env.leak_check(2)
    check(leak == 0, f"leak_check after resign / adjudicate: {leak}")

    print("ALL OK" if not FAIL else f"{len(FAIL)} FAILURES")
    sys.exit(1 if FAIL else 0)


if __name__ == "__main__":
    main()
