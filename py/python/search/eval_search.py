"""Win rate of a player (raw net, pUCT search, or bot) against Rust bots or another player, both seats, with
95% Wilson intervals (draws count half) and time per move.

    python -I py/python/search/eval_search.py --player search:runs/long/latest.pt,sims=64,dets=4 --opponents heuristic greedy:1 --games 200
    python -I py/python/search/eval_search.py --player net:runs/long/latest.pt --opponents heuristic
    python -I py/python/search/eval_search.py --player search:ck.pt,sims=32 --vs net:ck.pt --games 200

--pool / --decks default to the main checkout's generated data when this worktree has none.
"""
import os, sys  # noqa: E401
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import argparse  # noqa: E402
import json  # noqa: E402
import math  # noqa: E402
import time  # noqa: E402

import player as P  # noqa: E402  (first: sets up sys.path for train/ and the user site-packages)
import numpy as np  # noqa: E402
import torch  # noqa: E402
from envutil import ROOT, make_env, wilson  # noqa: E402


def play(env, a, b, games, seed=0, log_every=0):
    """a: player; b: a Rust bot kind (str) or a player. a takes seat (env % 2) ^ 1... alternating seats.
    Returns result dict from a's point of view."""
    n = env.n_envs
    a_seat = (np.arange(n) + seed) % 2  # a's seat per env (both seats equally)
    env.set_bot(0, None)
    env.set_bot(1, None)
    env.reset()
    if isinstance(b, str):
        for s in (0, 1):
            env.set_bot(s, b, [int(i) for i in np.nonzero(a_seat == 1 - s)[0]])
    quota = math.ceil(games / n)
    got = np.zeros(n, np.int64)
    score = np.zeros(2)
    count = np.zeros(2)
    turns = []
    t0 = time.perf_counter()
    last = t0
    pending = None
    while (got < quota).any():
        obs = env.observe()
        seat = obs["seat"]
        act = np.zeros(n, np.int64)
        # envs whose quota is met keep running (results ignored) but play action 0 instead of the players
        mine = np.nonzero((seat == a_seat) & (got < quota))[0]
        if len(mine):
            act[mine] = a.act(env, obs, mine)
        if not isinstance(b, str):
            theirs = np.nonzero((seat != a_seat) & (got < quota))[0]
            if len(theirs):
                act[theirs] = b.act(env, obs, theirs)
        out = env.step(act)
        d = out["done"]
        for i in np.nonzero(d)[0]:
            if got[i] >= quota:
                continue
            got[i] += 1
            s = a_seat[i]
            w = out["winner"][i]
            score[s] += 0.5 if w == 2 else float(w == s)
            count[s] += 1
            turns.append(int(out["turns"][i]))
        if log_every and time.perf_counter() - last > log_every:
            last = time.perf_counter()
            tot = count.sum()
            print(f"  .. {int(tot)} games, {100 * score.sum() / max(tot, 1):.1f}%  ({last - t0:.0f}s)", flush=True)
    dt = time.perf_counter() - t0
    tot = count.sum()
    p, lo, hi = wilson(score.sum(), tot)
    return {
        "player": a.name, "opponent": b if isinstance(b, str) else b.name, "games": int(tot), "win": p, "lo": lo, "hi": hi,
        "win_seat0": score[0] / max(count[0], 1), "win_seat1": score[1] / max(count[1], 1),
        "mean_turns": float(np.mean(turns)) if turns else 0.0, "seconds": dt,
        "ms_per_move": 1000 * a.seconds / max(a.moves, 1), "moves": int(a.moves),
        "opp_ms_per_move": (1000 * b.seconds / max(b.moves, 1)) if not isinstance(b, str) else None,
    }


def fmt(r):
    s = (f"{r['player']}  vs {r['opponent']:<11} {100 * r['win']:5.1f}% [{100 * r['lo']:.1f}, {100 * r['hi']:.1f}]  n={r['games']}  "
         f"seat0 {100 * r['win_seat0']:.0f}% seat1 {100 * r['win_seat1']:.0f}%  turns {r['mean_turns']:.1f}  "
         f"{r['ms_per_move']:.1f} ms/move ({r['moves']} moves)  ({r['seconds']:.0f}s)")
    if r.get("opp_ms_per_move") is not None:
        s += f"  opp {r['opp_ms_per_move']:.1f} ms/move"
    return s


def main():
    main_root = os.path.abspath(os.path.join(ROOT, "..", "..", ".."))  # .claude/worktrees/<name> -> main checkout
    def_pool = "data/real_cards.json" if os.path.exists(os.path.join(ROOT, "data", "real_cards.json")) else os.path.join(main_root, "data", "real_cards.json")
    def_decks = "decks/real/**/*.txt" if os.path.isdir(os.path.join(ROOT, "decks", "real")) else os.path.join(main_root, "decks", "real", "**", "*.txt")
    ap = argparse.ArgumentParser()
    ap.add_argument("--player", required=True)
    ap.add_argument("--opponents", nargs="*", default=[])
    ap.add_argument("--vs", nargs="*", default=[], help="player specs for head-to-head")
    ap.add_argument("--games", type=int, default=200)
    ap.add_argument("--envs", type=int, default=64)
    ap.add_argument("--seed", type=int, default=12345)
    ap.add_argument("--pool", default=def_pool)
    ap.add_argument("--decks", default=def_decks)
    ap.add_argument("--max-tokens", type=int, default=None)
    ap.add_argument("--max-actions", type=int, default=None)
    ap.add_argument("--cpu", action="store_true")
    ap.add_argument("--log-every", type=float, default=60)
    ap.add_argument("--json", default=None, help="append results as JSON lines")
    a = ap.parse_args()
    dev = torch.device("cpu" if a.cpu or not torch.cuda.is_available() else "cuda")
    ck = next((P.parse_spec(s)[1] for s in [a.player] + a.vs if not s.startswith("bot:")), None)
    T, A = (112, 64) if ck is None else P.ckpt_env_sizes(ck)
    cfg_env = {"pool": a.pool, "decks": a.decks, "max_tokens": a.max_tokens or T, "max_actions": a.max_actions or A}
    n_envs = max(2, min(a.envs, a.games))
    for opp in a.opponents + a.vs:
        env = make_env(cfg_env, n_envs=n_envs, seed=a.seed)
        pa = P.make_player(a.player, env, dev)
        pb = opp if opp in a.opponents else P.make_player(opp, env, dev)
        r = play(env, pa, pb, a.games, log_every=a.log_every)
        print(fmt(r), flush=True)
        if a.json:
            with open(a.json, "a") as f:
                f.write(json.dumps(r) + "\n")
        del env


if __name__ == "__main__":
    main()
