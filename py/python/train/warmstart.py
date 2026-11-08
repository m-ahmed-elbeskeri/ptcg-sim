"""Behaviour-cloning warm start.

The teacher (`bc.teacher`) is a Rust bot by default: `greedy:2` (or `heuristic`, `greedy:N`,
`mcts:N`). Every learner row's target is `VecEnv.teacher_actions(kind)`, the move that bot would play
from the acting seat's own view, and the teacher's move is also what gets played. `scripted` selects
`envutil.Teacher`, the old Python priority policy over action tokens (~34% vs the Rust heuristic).
Games are teacher self-play plus teacher vs the Rust bots in `bc.bots`, so the value head also learns
to predict winners in both settings (TD(lambda) targets, the same GAE machinery as PPO). All aux heads
train too (hidden-card labels from `VecEnv.hidden_labels()`, in every game).

Teacher cost per step (256 envs, shared machine): heuristic ~0.1 ms, greedy:1 ~25 ms, greedy:2
~50 ms, mcts:50 ~0.7 s; greedy:2 adds well under the BC update time per rollout.

    python -I py/python/train/warmstart.py --config py/python/train/configs/smoke.yaml --updates 30
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # python -I drops the script dir
import envutil  # noqa: F401,E402

import time  # noqa: E402

import torch  # noqa: E402

from envutil import make_teacher  # noqa: E402
from league import League  # noqa: E402
from ppo import Runner, update  # noqa: E402


def make_bc_runner(env, model, device, cfg):
    bc = cfg["bc"]
    league = League({"self": bc.get("self", 0.5), "snapshots": 0.0, "bots": bc.get("bots", {"heuristic": 0.5}), "seed": cfg.get("seed", 0)})
    teacher = make_teacher(bc.get("teacher", "greedy:2"), env, device, temp=bc.get("teacher_temp", 1.0))
    rcfg = dict(cfg["ppo"])
    rcfg["rollout_len"] = bc.get("rollout_len", rcfg["rollout_len"])
    return Runner(env, model, league, device, rcfg, teacher=teacher)


def bc_step(runner, model, opt, cfg, lr):
    """One BC iteration: teacher rollout + supervised epochs. Returns a stats dict."""
    t0 = time.perf_counter()
    c = runner.collect(mode="bc")
    adv, ret = runner.gae(cfg["ppo"].get("lam", 0.95))
    t1 = time.perf_counter()
    ucfg = dict(cfg["ppo"])
    ucfg["bc_epochs"] = cfg["bc"].get("epochs", 2)
    st = update(model, opt, runner, adv, ret, ucfg, "bc", cfg["bc"].get("ent_coef", 0.0), lr)
    st.update(c)
    st["t_train"] = time.perf_counter() - t1
    st["t_total"] = time.perf_counter() - t0
    return st


def main():
    import argparse

    from train import load_config, main_with  # train.py drives the BC stage too

    ap = argparse.ArgumentParser()
    ap.add_argument("--config", required=True)
    ap.add_argument("--updates", type=int, default=None)
    ap.add_argument("--run", default=None)
    a = ap.parse_args()
    cfg = load_config(a.config)
    if a.updates is not None:
        cfg["bc"]["updates"] = a.updates
    cfg["ppo_updates"] = 0
    cfg["ppo_minutes"] = 0
    if a.run:
        cfg["name"] = a.run
    main_with(cfg, resume=True)


if __name__ == "__main__":
    main()
