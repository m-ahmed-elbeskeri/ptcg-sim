"""Q1: checkpoint round robin (raw net pilots, sampling) on the meta-weighted deck pool, both seats, + vs fixed bots.

    python -I evals/2026-11-11/h2h.py --games 1500 --bot-games 400 --out evals/2026-11-11/q1_h2h.jsonl
Results are appended as JSON lines (resumable: pairs already in --out are skipped).
"""
import os, sys, json, argparse, itertools, time
ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "py", "python", "search"))
import player as P  # noqa: E402
import eval_search as ES  # noqa: E402
import torch  # noqa: E402
from envutil import make_env  # noqa: E402
import gc  # noqa: E402

_orig_load = P.load_model


def _slim_load(path, env, device):
    """player.load_model caches the whole checkpoint dict (optimizer + 12 league snapshots, ~150 MB each);
    keep only the update number so several nets fit in this laptop's RAM."""
    m, ck = _orig_load(path, env, device)
    if "opt" in ck:
        slim = {"update": ck.get("update"), "cfg": ck.get("cfg")}
        P._MODELS[(os.path.abspath(path), str(device))] = (m, slim)
        gc.collect()
        return m, slim
    return m, ck


P.load_model = _slim_load

CKPTS = {
    "u2254": "py/python/train/runs/vast_4090/best.pt",
    "u2291": "py/python/train/runs/vast_4090/latest.pt",
    "u3651": "py/python/train/runs/vast_next/best.pt",
    "u3754": "py/python/train/runs/vast_next/latest.pt",
}

ap = argparse.ArgumentParser()
ap.add_argument("--games", type=int, default=1500)
ap.add_argument("--bot-games", type=int, default=400)
ap.add_argument("--bots", nargs="*", default=["heuristic", "greedy:2"])
ap.add_argument("--envs", type=int, default=256)
ap.add_argument("--players", nargs="*", default=list(CKPTS))
ap.add_argument("--extra", nargs="*", default=[], help="name=path extra checkpoints")
ap.add_argument("--only-vs", default=None, help="only pairs involving this name")
ap.add_argument("--no-pairs", action="store_true")
ap.add_argument("--seed", type=int, default=777)
ap.add_argument("--out", required=True)
a = ap.parse_args()
os.chdir(ROOT)
for e in a.extra:
    k, _, v = e.partition("="); CKPTS[k] = v; a.players.append(k)
done = set()
if os.path.exists(a.out):
    for l in open(a.out):
        r = json.loads(l); done.add((r["a"], r["b"]))
dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
cfg_env = {"pool": "data/real_cards.json", "decks": "decks/real/**/*.txt", "max_tokens": 112, "max_actions": 64,
           "deck_weights": "py/python/train/configs/meta_weights.json"}
env = make_env(cfg_env, n_envs=a.envs, seed=a.seed)
jobs = []
if not a.no_pairs:
    jobs += [(x, y) for x, y in itertools.combinations(a.players, 2) if a.only_vs in (None, x, y)]
jobs += [(x, "bot:" + b) for x in a.players for b in a.bots if a.only_vs in (None, x)]
for k, (x, y) in enumerate(jobs):
    if (x, y) in done:
        continue
    pa = P.make_player("net:" + CKPTS[x], env, dev)
    if y.startswith("bot:"):
        pb, n = y[4:], a.bot_games
    else:
        pb, n = P.make_player("net:" + CKPTS[y], env, dev), a.games
    pa.moves = pa.seconds = 0
    r = ES.play(env, pa, pb, n, seed=k, log_every=120)
    r.update(a=x, b=y, score=r["win"] * r["games"])
    print(x, "vs", y, ES.fmt(r), flush=True)
    with open(a.out, "a") as f:
        f.write(json.dumps(r) + "\n")
