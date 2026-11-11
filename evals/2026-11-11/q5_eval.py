"""Q5: after the laptop A/B, each arm's checkpoint: behaviour indicators (behaviour.py, --bgames per matchup) and
win rate vs the starting checkpoint u3754 (h2h on the meta-weighted pool, --games, both seats)."""
import os, sys, json, argparse
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "py", "python", "search"))
sys.path.insert(0, os.path.join(ROOT, "py", "python", "train"))
import player as P  # noqa: E402
import eval_search as ES  # noqa: E402
import torch  # noqa: E402
from envutil import make_env  # noqa: E402
from behaviour import BehaviourEval, DEFAULT_MATCHUPS  # noqa: E402

_orig_load = P.load_model


def _slim_load(path, env, device):  # drop optimizer / league snapshots from player.load_model's cache (RAM)
    m, ck = _orig_load(path, env, device)
    slim = {"update": ck.get("update"), "cfg": ck.get("cfg")}
    P._MODELS[(os.path.abspath(path), str(device))] = (m, slim)
    return m, slim


P.load_model = _slim_load

ap = argparse.ArgumentParser()
ap.add_argument("--arms", nargs="+", required=True, help="name=ckpt")
ap.add_argument("--ref", default="py/python/train/runs/vast_next/latest.pt")
ap.add_argument("--games", type=int, default=2048)
ap.add_argument("--bgames", type=int, default=128)
ap.add_argument("--out", required=True)
a = ap.parse_args()
os.chdir(ROOT)
dev = torch.device("cuda")
cfg_env = {"pool": "data/real_cards.json", "decks": "decks/real/**/*.txt", "max_tokens": 112, "max_actions": 64,
           "deck_weights": "py/python/train/configs/meta_weights.json"}
env = make_env(cfg_env, n_envs=256, seed=4242)
ref = P.make_player("net:" + a.ref, env, dev)
be = BehaviourEval({"games": a.bgames, "envs": 64, "matchups": DEFAULT_MATCHUPS}, cfg_env, dev, seed=99)
for k, arm in enumerate(a.arms):
    name, _, ck = arm.partition("=")
    p = P.make_player("net:" + ck, env, dev)
    r = {"arm": name, "ckpt": ck, "update": p.name.split("@")[-1]}
    if os.path.abspath(ck) != os.path.abspath(a.ref):
        h = ES.play(env, p, ref, a.games, seed=k)
        r.update(vs_ref=h["win"], lo=h["lo"], hi=h["hi"], games=h["games"])
    r["behaviour"] = be.run(p.model, seed=5)
    print(json.dumps(r), flush=True)
    with open(a.out, "a") as f:
        f.write(json.dumps(r) + "\n")
    for key in [k for k in P._MODELS if k[0] != os.path.abspath(a.ref)]:
        del P._MODELS[key]
