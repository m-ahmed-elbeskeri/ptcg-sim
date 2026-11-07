"""Tiny pure-numpy random agent loop: plays N games with uniformly random legal actions in both seats
(or against a Rust bot with --bot heuristic) and checks the reward bookkeeping.

    python -I py/python/random_agent.py --games 10000 --envs 1024
"""
import os
import site
import sys

# python -I drops the script's folder and the user site-packages (where numpy/torch may live) from sys.path
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import argparse
import time

import numpy as np

from common import default_decks, default_pool, ptcg_py


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--pool", default=default_pool())
    ap.add_argument("--decks", default="decks/real/**/*.txt")
    ap.add_argument("--games", type=int, default=10_000)
    ap.add_argument("--envs", type=int, default=1024)
    ap.add_argument("--threads", type=int, default=0)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--bot", default=None, help="make seat 1 a Rust bot: random|heuristic|greedy[:w]|mcts[:it]")
    ap.add_argument("--leak-check", action="store_true")
    a = ap.parse_args()

    decks = default_decks(a.decks)
    env = ptcg_py.VecEnv(a.pool, decks, n_envs=a.envs, seed=a.seed, threads=a.threads)
    print(f"{env.n_decks} decks loaded ({len(env.deck_errors)} skipped), {env.n_cards} cards, {env.n_envs} envs")
    for e in env.deck_errors[:5]:
        print("  skipped:", e)
    if a.bot:
        env.set_bot(1, a.bot)
    env.reset()
    rng = np.random.default_rng(a.seed)

    games = 0
    steps = 0
    reward_sum = np.zeros(2)
    wins = np.zeros(3, dtype=np.int64)
    turns = []
    leaks = 0
    t0 = time.perf_counter()
    while games < a.games:
        obs = env.observe()
        n = obs["n_actions"]
        acts = (rng.random(n.shape[0]) * n).astype(np.int64)  # uniform legal index
        if a.leak_check and steps % 50 == 0:
            leaks += env.leak_check(2)
        out = env.step(acts)
        steps += n.shape[0]
        d = out["done"]
        if d.any():
            games += int(d.sum())
            reward_sum += out["reward"].sum(axis=0)
            wins += np.bincount(out["winner"][d], minlength=3)[:3]
            turns.extend(out["turns"][d].tolist())
        else:
            assert out["reward"].sum() == 0
    dt = time.perf_counter() - t0
    tot = reward_sum.sum()
    print(f"games {games}  env-steps {steps}  {steps / dt:,.0f} env-steps/s  {games / dt:,.0f} games/s  ({dt:.1f}s)")
    print(f"reward sum {tot:.1f} (seat0 {reward_sum[0]:.1f}, seat1 {reward_sum[1]:.1f}) == games {games}: {abs(tot - games) < 1e-6}")
    print(f"wins seat0/seat1/draw: {wins.tolist()}  mean turns {np.mean(turns):.1f}")
    dt_, da_, ml = env.stats()
    print(f"tokens dropped {dt_}, actions dropped {da_}, max legal actions seen {ml}")
    if a.leak_check:
        print(f"leak_check: {leaks} env-observations changed under determinize (want 0)")
    assert abs(tot - games) < 1e-6


if __name__ == "__main__":
    main()
