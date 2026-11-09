"""Hidden-information test of the human-play view (ptcg_py.view_json, py/src/view.rs).

Random self-play over many envs; at every step:
- view_leak_check: each seat's view (the acting seat with its legal actions, and the waiting seat) must be
  identical when that seat's hidden cards are re-dealt (Game::determinize). Must be 0.
- structural checks: the opponent's hand is never listed (count + known cards only), own hand is complete,
  the action list matches describe_actions(), the view is valid JSON.
- keep_final: finished games are kept and get an end reason.

    python -I py/tests/view_check.py [--envs 128 --steps 300]
"""
import argparse
import glob
import json
import os
import site
import sys

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "py"))
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402
import ptcg_py  # noqa: E402


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--envs", type=int, default=128)
    ap.add_argument("--steps", type=int, default=300)
    ap.add_argument("--samples", type=int, default=3)
    a = ap.parse_args()
    decks = sorted(glob.glob(os.path.join(ROOT, "decks/real/**/*.txt"), recursive=True))
    assert decks, "no decks: run python -I tools/build_pool.py"
    env = ptcg_py.VecEnv(os.path.join(ROOT, "data/real_cards.json"), decks, n_envs=a.envs, seed=7, max_tokens=112, max_actions=64)
    env.reset()
    ptcg_py.keep_final(env, True)
    rng = np.random.default_rng(0)
    leaks = {"acting": 0, "seat0": 0, "seat1": 0}
    checked = 0
    finals = 0
    reasons = {}
    for t in range(a.steps):
        leaks["acting"] += ptcg_py.view_leak_check(env, a.samples, None, t)
        leaks["seat0"] += ptcg_py.view_leak_check(env, a.samples, 0, t)
        leaks["seat1"] += ptcg_py.view_leak_check(env, a.samples, 1, t)
        obs = env.observe()
        for i in range(0, a.envs, 16):
            v = json.loads(ptcg_py.view_json(env, i))
            assert v["you_act"]
            assert v["opp"]["hand"] is None
            assert len(v["opp"]["hand_known"]) <= v["opp"]["hand_count"]
            assert len(v["you"]["hand"]) == v["you"]["hand_count"]
            descs = env.describe_actions(i)[: int(obs["n_actions"][i])]
            assert [x["text"] for x in v["actions"]] == descs, (i, v["actions"], descs)
            # structured action fields (UI direct manipulation): consistent with the hand / board
            for x in v["actions"]:
                if "hand" in x:
                    assert v["you"]["hand"][x["hand"]]["id"] == x["card"], x
                if "slot" in x and x["verb"] != "trainer":
                    side = v["you"] if x["side"] == "you" else v["opp"]
                    assert x["slot"] < max(1, len(side["pokemon"])), (x, len(side["pokemon"]))
                if x["verb"] == "attack":
                    assert "attack" in x and "attacker" in x, x
                if x["verb"] in ("evolve", "attach"):
                    assert x["side"] == "you" and "card" in x, x
            w = json.loads(ptcg_py.view_json(env, i, 1 - v["seat"]))
            assert not w["you_act"] and w["actions"] == []
            assert w["opp"]["hand"] is None
            checked += 1
        n = obs["n_actions"]
        out = env.step((rng.random(a.envs) * n).astype(np.int64))
        for i in np.nonzero(out["done"])[0]:
            f = json.loads(ptcg_py.view_json(env, int(i), 0, True))
            assert f["over"]
            reasons[f["end_reason"]] = reasons.get(f["end_reason"], 0) + 1
            finals += 1
    print(f"view leaks {leaks} over {a.steps} steps x {a.envs} envs; {checked} views checked; {finals} finished games {reasons}")
    print("leak_check (tokens):", env.leak_check(2))
    assert sum(leaks.values()) == 0, leaks
    print("OK")


if __name__ == "__main__":
    main()
