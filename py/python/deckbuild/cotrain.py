"""Builder <-> trainer co-evolution: alternate deck-building rounds and PPO rounds.

The pilot network is deck-conditioned and has only seen tournament decks, so it may misplay a novel deck
(and so under-rate it). Each round:
  1. build.py with the current checkpoint, `cotrain.enabled=true`: the best / novel built decks are written to
     `cotrain.dir` (default decks/built/cotrain/, the newest `cotrain.keep` files are kept);
  2. train.py resumes its run with `env.extra_decks=<cotrain.dir>/*.txt` (`env.extra_repeat` copies of each in
     the dealing list) for `--train-minutes`, so self-play / league games now include the built decks;
  3. the next build round uses the run's new latest.pt (re-scoring everything with the better pilot: each round
     is a fresh build named <name>_r<k>, seeded again from the tournament decks plus the cotrain folder is NOT
     re-read as seeds, so a deck must keep winning under the improved pilot to survive).

    python -I py/python/deckbuild/cotrain.py --build-config py/python/deckbuild/configs/vast.json \
        --train-config py/python/train/configs/vast_4090.yaml --rounds 4 --build-minutes 90 --train-minutes 120

The trainer side is only the config key `env.extra_decks` (glob or list of globs, default absent = off) and
`env.extra_repeat` (default 1) in py/python/train/envutil.make_env.
"""
import argparse
import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))


def run_name(train_cfg, override=None):
    if override:
        return override
    with open(train_cfg) as f:
        for line in f:
            if line.startswith("name:"):
                return line.split(":", 1)[1].split("#")[0].strip()
    return os.path.splitext(os.path.basename(train_cfg))[0]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--build-config", required=True)
    ap.add_argument("--train-config", required=True)
    ap.add_argument("--train-name", default=None, help="train.py run name (default: the config's name)")
    ap.add_argument("--ckpt", default=None, help="pilot for round 0 (default: the run's latest.pt, else the build config's ckpt)")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("--start-round", type=int, default=0)
    ap.add_argument("--build-minutes", type=float, default=60)
    ap.add_argument("--train-minutes", type=float, default=60)
    ap.add_argument("--extra-repeat", type=int, default=2)
    ap.add_argument("--build-set", nargs="*", default=[])
    ap.add_argument("--train-set", nargs="*", default=[])
    a = ap.parse_args()
    with open(a.build_config) as f:
        bcfg = json.load(f)
    base = bcfg.get("name", "build")
    cdir = bcfg.get("cotrain", {}).get("dir", "decks/built/cotrain")
    tname = run_name(a.train_config, a.train_name)
    latest = os.path.join(ROOT, "py", "python", "train", "runs", tname, "latest.pt")
    py = sys.executable
    for r in range(a.start_round, a.rounds):
        ckpt = a.ckpt if (r == a.start_round and a.ckpt) else (latest if os.path.exists(latest) else None)
        cmd = [py, "-I", os.path.join(HERE, "build.py"), "--config", a.build_config, "--set", f"name={base}_r{r}",
               f"budget_minutes={a.build_minutes}", "cotrain.enabled=true"] + a.build_set
        if ckpt:
            cmd.append(f"ckpt={ckpt}")
        print("== build round", r, " ".join(cmd), flush=True)
        subprocess.check_call(cmd, cwd=ROOT)
        cmd = [py, "-I", os.path.join(ROOT, "py", "python", "train", "train.py"), "--config", a.train_config, "--set",
               f"env.extra_decks={cdir}/*.txt", f"env.extra_repeat={a.extra_repeat}", f"ppo_minutes={a.train_minutes}"] + a.train_set
        if a.train_name:
            cmd += ["--name", a.train_name]
        print("== train round", r, " ".join(cmd), flush=True)
        subprocess.check_call(cmd, cwd=ROOT)


if __name__ == "__main__":
    main()
