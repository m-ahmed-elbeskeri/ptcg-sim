"""Throughput benchmark: env-steps/s of observe() + random actions + step() for several n_envs.

    python -I py/python/bench.py --envs 1024 4096 --seconds 10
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


def run(n_envs, seconds, threads, pool, decks, observe=True):
    env = ptcg_py.VecEnv(pool, decks, n_envs=n_envs, seed=7, threads=threads)
    env.reset()
    rng = np.random.default_rng(0)
    obs = env.observe()
    n = obs["n_actions"].copy()
    # warm-up
    for _ in range(20):
        acts = (rng.random(n_envs) * n).astype(np.int64)
        env.step(acts)
        n = env.observe()["n_actions"].copy()
    steps = games = 0
    t_obs = t_step = 0.0
    t0 = time.perf_counter()
    while time.perf_counter() - t0 < seconds:
        acts = (rng.random(n_envs) * n).astype(np.int64)
        a = time.perf_counter()
        out = env.step(acts)
        b = time.perf_counter()
        if observe:
            n = env.observe()["n_actions"]
        c = time.perf_counter()
        t_step += b - a
        t_obs += c - b
        steps += n_envs
        games += int(out["done"].sum())
    dt = time.perf_counter() - t0
    print(f"n_envs {n_envs:5d}: {steps / dt:>10,.0f} env-steps/s  {games / dt:>8,.0f} games/s  "
          f"(step {1e3 * t_step * n_envs / steps:.2f} ms, observe {1e3 * t_obs * n_envs / steps:.2f} ms per batch)")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--envs", type=int, nargs="+", default=[1024, 4096])
    ap.add_argument("--seconds", type=float, default=10)
    ap.add_argument("--threads", type=int, default=0)
    ap.add_argument("--pool", default=default_pool())
    ap.add_argument("--decks", default="decks/real/**/*.txt")
    a = ap.parse_args()
    decks = default_decks(a.decks)
    for n in a.envs:
        run(n, a.seconds, a.threads, a.pool, decks)


if __name__ == "__main__":
    main()
