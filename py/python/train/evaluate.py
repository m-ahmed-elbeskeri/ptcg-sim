"""Win rate of a checkpoint (or the scripted teacher / uniform random) against Rust bots, both seats,
on the real tournament decks, with 95% Wilson intervals (draws count half).

    python -I py/python/train/evaluate.py --ckpt runs/smoke/latest.pt --opponents heuristic greedy:2 mcts:200 --games 400
    python -I py/python/train/evaluate.py --player teacher --opponents heuristic random
    python -I py/python/train/evaluate.py --player bot:greedy:2 --opponents heuristic

--adjudicate-turn T ends games still running at turn T with VecEnv.adjudicate (static evaluation),
which cuts the long tail of slow games (off by default).
"""
import os, sys  # noqa: E401
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # python -I drops the script dir
import envutil  # noqa: F401,E402  (sys.path set-up)

import argparse
import math
import time

import numpy as np
import torch

from envutil import Teacher, make_env, sample_masked, trimmed, wilson


@torch.no_grad()
def evaluate(policy, cfg_env, opponent, games=400, n_envs=256, device=None, greedy=False, seed=12345, env=None, adjudicate_turn=None):
    """policy: a PTCGNet, "teacher" (scripted), "bot:<kind>" (a Rust bot via teacher_actions), or "uniform".
    Returns dict with win rate, interval, per-seat rates."""
    device = device or torch.device("cuda" if torch.cuda.is_available() else "cpu")
    n_envs = max(2, min(n_envs, games))
    own_env = env is None
    if own_env:
        env = make_env(cfg_env, n_envs=n_envs, seed=seed)
    n_envs = env.n_envs
    bot_seat = np.arange(n_envs) % 2
    env.set_bot(0, None)
    env.set_bot(1, None)
    env.reset()
    env.set_bot(0, opponent, [int(i) for i in np.nonzero(bot_seat == 0)[0]])
    env.set_bot(1, opponent, [int(i) for i in np.nonzero(bot_seat == 1)[0]])
    quota = math.ceil(games / n_envs)
    got = np.zeros(n_envs, np.int64)
    score = np.zeros(2)  # learner score by learner seat
    count = np.zeros(2)
    turns = []
    teacher = None
    bot = policy[4:] if isinstance(policy, str) and policy.startswith("bot:") else None
    adjudicated = 0
    if policy == "teacher":
        ci, cf = env.card_table()
        teacher = Teacher(ci, cf, device)
    elif policy != "uniform" and bot is None:
        policy.eval()
    t0 = time.perf_counter()
    steps = 0
    while (got < quota).any():
        obs = env.observe()
        n = obs["n_actions"]
        outs = []
        if adjudicate_turn:
            late = np.nonzero(obs["tok_float"][:, 0, 0] * 50 >= adjudicate_turn - 0.5)[0]
            if len(late):
                outs.append(env.adjudicate([int(i) for i in late]))
                adjudicated += len(late)
                obs = env.observe()
                n = obs["n_actions"]
        if bot is not None:
            act = env.teacher_actions(bot, seed=steps).astype(np.int64)
        elif policy == "uniform":
            act = (np.random.default_rng(steps).random(n_envs) * n).astype(np.int64)
        else:
            x = [torch.from_numpy(obs[k]).to(device) for k in ("tok_int", "tok_float", "tok_len", "act_int", "act_float", "act_mask", "n_actions")]
            x = trimmed(*x)
            if teacher is not None:
                a = teacher.act(x[0], x[1], x[3], x[4], x[5])
            else:
                with torch.autocast(device.type, dtype=torch.bfloat16, enabled=device.type == "cuda"):
                    logits, _, _ = policy(*x)
                a = sample_masked(logits, greedy=greedy)
            act = a.cpu().numpy()
        outs.append(env.step(act))
        steps += n_envs
        for out in outs:
            d = out["done"]
            if not d.any():
                continue
            for i in np.nonzero(d)[0]:
                if got[i] >= quota:
                    continue
                got[i] += 1
                ls = 1 - bot_seat[i]
                w = out["winner"][i]
                score[ls] += 0.5 if w == 2 else float(w == ls)
                count[ls] += 1
                turns.append(int(out["turns"][i]))
    dt = time.perf_counter() - t0
    if own_env:
        del env
    else:
        env.set_bot(0, None)
        env.set_bot(1, None)
    tot = count.sum()
    p, lo, hi = wilson(score.sum(), tot)
    return {
        "opponent": opponent, "games": int(tot), "win": p, "lo": lo, "hi": hi,
        "win_seat0": score[0] / max(count[0], 1), "win_seat1": score[1] / max(count[1], 1),
        "mean_turns": float(np.mean(turns)) if turns else 0.0, "seconds": dt, "steps_per_s": steps / dt,
        "adjudicated": adjudicated,
    }


def fmt(r):
    return (f"vs {r['opponent']:<11} {100 * r['win']:5.1f}% [{100 * r['lo']:.1f}, {100 * r['hi']:.1f}]  n={r['games']}  "
            f"seat0 {100 * r['win_seat0']:.0f}% seat1 {100 * r['win_seat1']:.0f}%  turns {r['mean_turns']:.1f}  ({r['seconds']:.0f}s)")


def main():
    from model import build_model

    ap = argparse.ArgumentParser()
    ap.add_argument("--ckpt", default=None)
    ap.add_argument("--player", default="ckpt", help="ckpt | teacher | uniform | bot:<kind>")
    ap.add_argument("--adjudicate-turn", type=int, default=None)
    ap.add_argument("--opponents", nargs="+", default=["heuristic", "greedy:2", "mcts:200"])
    ap.add_argument("--games", type=int, default=400)
    ap.add_argument("--envs", type=int, default=256)
    ap.add_argument("--greedy", action="store_true", help="argmax instead of sampling")
    ap.add_argument("--decks", default="decks/real/**/*.txt")
    ap.add_argument("--pool", default="data/real_cards.json")
    a = ap.parse_args()
    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    cfg_env = {"pool": a.pool, "decks": a.decks, "max_tokens": 112, "max_actions": 64}
    if a.player == "ckpt":
        ck = torch.load(a.ckpt, map_location="cpu", weights_only=False)
        cfg = ck["cfg"]
        cfg_env.update({k: v for k, v in cfg["env"].items() if k in ("max_tokens", "max_actions")})
        env0 = make_env(cfg_env, n_envs=2)
        import ptcg_py

        model = build_model(env0, ptcg_py.layout(), cfg).to(dev)
        model.load_state_dict(ck["model"])
        policy = model
        print(f"checkpoint {a.ckpt}: update {ck.get('update')}, env steps {ck.get('env_steps')}")
    else:
        policy = a.player
    for opp in a.opponents:
        n = a.games
        envs = a.envs if not opp.startswith("mcts") else min(a.envs, 128)
        r = evaluate(policy, cfg_env, opp, games=n, n_envs=envs, device=dev, greedy=a.greedy, adjudicate_turn=a.adjudicate_turn)
        print(fmt(r), flush=True)


if __name__ == "__main__":
    main()
