"""Watch network-piloted games of one matchup and keep a readable log of every decision.

    python -I py/python/deckbuild/watch_games.py --ckpt CKPT --a decks/real/559/02_Crustle.txt \
        --b decks/real/583/01_Dragapult.txt --games 20 --out logs/crustle_vs_dragapult.jsonl

Each game is played with the same raw-policy sampling as `arena.py` (Gumbel, temperature 1), both seats piloted by
the net; half the games put deck A in seat 0. One JSON line per game: winner seat, deck per seat, turns, and the
decision list `[turn, seat, prizes_left_seat0, prizes_left_seat1, chosen action text, n_legal(, attacks on offer)]`
(the 7th field only when an attack is legal). Used for the
meta-check follow-up (decks/meta_check/pilot_audit.md).
"""
import argparse
import json
import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, _HERE)
from arena import Arena, ptcg_py  # noqa: E402
import numpy as np  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(_HERE)))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt", required=True)
    ap.add_argument("--a", required=True)
    ap.add_argument("--b", required=True)
    ap.add_argument("--games", type=int, default=20)
    ap.add_argument("--seed", type=int, default=7)
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "real_cards.json"))
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

    dt = ptcg_py.DeckTools(args.pool)
    decks = [sorted(dt.load(p)) for p in (args.a, args.b)]
    n = args.games
    ar = Arena(args.pool, args.ckpt, args.a, n_envs=n, seed=args.seed, max_batch=256)
    ar.set_decks(decks)
    env = ar.env
    matches = [(k, k % 2, 1 - k % 2, int(args.seed * 1000 + k // 2)) for k in range(n)]
    ptcg_py.schedule(env, matches, restart=True)
    logs = {k: [] for k in range(n)}
    res = {}
    mids = np.asarray(ptcg_py.match_ids(env))
    while len(res) < n:
        obs = env.observe()
        rows = np.nonzero(mids >= 0)[0]
        act = np.zeros(env.n_envs, np.int64)
        if len(rows):
            act[rows] = ar._net_act(obs, rows)
        hl = env.hidden_labels(8)
        for i in rows:
            m = int(mids[i])
            desc = env.describe_actions(int(i))
            seat = int(hl["seat"][i])
            mine, theirs = int(hl["my_prize_n"][i]), int(hl["opp_prize_n"][i])
            pz = (mine, theirs) if seat == 0 else (theirs, mine)
            turn = int(round(float(obs["tok_float"][i, 0, 0]) * 50))
            a = int(act[i])
            row = [turn, seat, pz[0], pz[1], desc[a] if a < len(desc) else f"#{a}", len(desc)]
            if any(" attacks with " in d for d in desc):
                # the attacks on offer (to see what the pilot passed up)
                row.append([d for d in desc if " attacks with " in d])
            logs[m].append(row)
        out = env.step(act)
        for i in np.nonzero(out["done"] & (mids >= 0))[0]:
            m = int(mids[i])
            if m not in res:
                res[m] = (int(out["winner"][i]), int(out["turns"][i]))
        mids = np.asarray(ptcg_py.match_ids(env))
        if not (mids >= 0).any() and ptcg_py.pending(env) == 0:
            break
    ptcg_py.unschedule(env)
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    names = [os.path.basename(args.a), os.path.basename(args.b)]
    with open(args.out, "w", encoding="utf-8") as f:
        for k in range(n):
            a_seat = 0 if k % 2 == 0 else 1
            w, t = res.get(k, (-1, 0))
            f.write(json.dumps(dict(game=k, deck_seat0=names[0] if a_seat == 0 else names[1], a_seat=a_seat, winner=w,
                                    a_won=int(w == a_seat), turns=t, log=logs[k]), ensure_ascii=False) + "\n")
    wins = sum(1 for k in range(n) if res.get(k, (-1,))[0] == (0 if k % 2 == 0 else 1))
    print(f"{names[0]} vs {names[1]}: A won {wins}/{n}")


if __name__ == "__main__":
    main()
