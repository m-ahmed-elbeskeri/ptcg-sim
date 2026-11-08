"""Behaviour-cloning warm start.

What the API allows: VecEnv plays bot seats inside Rust and does not report the bots' chosen
actions (no hook in step()/set_bot(), and the Python side cannot clone a game), so the Rust
heuristic / greedy / MCTS moves cannot be recorded without changing py/src. Instead the learner
imitates `envutil.Teacher`, a scripted priority policy over the action tokens (develop the board,
attach, play Trainers, then attack with the biggest hit; ~34% vs the Rust heuristic and ~70% vs
random on the real decks, against 13% / 52% for uniform play). Games are teacher self-play plus
teacher vs the Rust heuristic, so the value head also learns to predict winners in both settings
(TD(lambda) targets, the same GAE machinery as PPO). All aux heads train too.

Next step for the bindings: expose the bot's move (e.g. `step()` returning the actions bot seats
played, or `bot_action(i, kind)` that returns the action index a bot would choose for env i's
acting seat); then this module can clone greedy / MCTS directly (set `teacher: rust` once it exists).

    python -I py/python/train/warmstart.py --config py/python/train/configs/smoke.yaml --updates 30
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # python -I drops the script dir
import envutil  # noqa: F401,E402

import time  # noqa: E402

import torch  # noqa: E402

from envutil import Teacher  # noqa: E402
from league import League  # noqa: E402
from ppo import Runner, update  # noqa: E402


def make_bc_runner(env, model, device, cfg):
    bc = cfg["bc"]
    league = League({"self": bc.get("self", 0.5), "snapshots": 0.0, "bots": bc.get("bots", {"heuristic": 0.5}), "seed": cfg.get("seed", 0)})
    ci, cf = env.card_table()
    teacher = Teacher(ci, cf, device, temp=bc.get("teacher_temp", 1.0))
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
