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

`--final-minutes M` adds a last build (<name>_final, no cotrain export) with the newest checkpoint after the rounds:
the headline result, judged by the most-trained pilot. `--round-build-set` overrides apply to the round builds only
(e.g. a cheaper final evaluation / no search verification there).

`--deadline EPOCH` (unix seconds) makes the whole thing fit a wall-clock box: every step's minutes shrink to what is
left (the final build's share is reserved first), and every child gets a hard timeout -- train.py gets SIGINT (it
finishes the update and saves latest.pt) and `--grace` seconds before a kill, build.py is killed (it saved state.pkl
after its last generation). Steps that no longer fit are skipped. A failed or killed round build is not fatal.
Every build also gets `deadline=<epoch>` + `final.reserve_minutes`: its search stops early when a generation would eat
into the final reserve, and the final build's verification (two pilots, ISMCTS) is time-boxed to the deadline
(`--final-overhead`: verification minutes per search minute of the final build).

The trainer side is only the config key `env.extra_decks` (glob or list of globs, default absent = off) and
`env.extra_repeat` (default 1) in py/python/train/envutil.make_env.
"""
import argparse
import json
import os
import signal
import subprocess
import sys
import time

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


def log(msg):
    print(f"[cotrain {time.strftime('%H:%M:%S')}] {msg}", flush=True)


def run(cmd, timeout=None, interrupt=False, grace=600):
    """Run a child; past `timeout` seconds SIGINT it (interrupt=True: train.py saves and exits) or kill it.
    -> exit code (None when it was stopped by the timeout)."""
    log(" ".join(cmd) + (f"   (timeout {timeout:.0f}s)" if timeout else ""))
    p = subprocess.Popen(cmd, cwd=ROOT)
    try:
        return p.wait(timeout=timeout)
    except subprocess.TimeoutExpired:
        if interrupt and os.name != "nt":
            log(f"timeout: SIGINT to pid {p.pid}, up to {grace}s for its save")
            p.send_signal(signal.SIGINT)
            try:
                p.wait(timeout=grace)
                return None
            except subprocess.TimeoutExpired:
                pass
        log(f"timeout: killing pid {p.pid}")
        p.kill()
        p.wait()
        return None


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
    ap.add_argument("--final-minutes", type=float, default=0, help="search minutes of a last build with the newest ckpt (0 = none)")
    ap.add_argument("--extra-repeat", type=int, default=2)
    ap.add_argument("--build-set", nargs="*", default=[])
    ap.add_argument("--round-build-set", nargs="*", default=[], help="extra build.py overrides for the round builds only")
    ap.add_argument("--train-set", nargs="*", default=[])
    ap.add_argument("--deadline", type=float, default=0, help="unix time by which everything must have exited")
    ap.add_argument("--build-overhead", type=float, default=0.6,
                    help="final evaluation + verification of a build as a fraction of its search minutes (for the deadline)")
    ap.add_argument("--final-overhead", type=float, default=None,
                    help="the same for the final build (default --build-overhead): its verification with two pilots and "
                         "ISMCTS gets final_minutes x this; with --deadline the final build gets deadline=<end> and "
                         "time-boxes its verification to it")
    ap.add_argument("--train-tail", type=float, default=420, help="seconds a train round needs after ppo_minutes (eval, saves)")
    ap.add_argument("--grace", type=float, default=600, help="seconds train.py gets after SIGINT")
    a = ap.parse_args()
    with open(a.build_config) as f:
        bcfg = json.load(f)
    base = bcfg.get("name", "build")
    for s in a.build_set:
        if s.startswith("name="):
            base = s.split("=", 1)[1]
    cdir = bcfg.get("cotrain", {}).get("dir", "decks/built/cotrain")
    for s in a.build_set:
        if s.startswith("cotrain.dir="):
            cdir = s.split("=", 1)[1]
    tname = run_name(a.train_config, a.train_name)
    latest = os.path.join(ROOT, "py", "python", "train", "runs", tname, "latest.pt")
    py = sys.executable
    ovh = 1 + a.build_overhead
    fovh = 1 + (a.final_overhead if a.final_overhead is not None else a.build_overhead)
    final_reserve = a.final_minutes * 60 * fovh

    def left(reserve=0.0):
        return (a.deadline - time.time() - reserve) if a.deadline else float("inf")

    def build(name, minutes, extra, ckpt, cotrain, deadline=0.0, reserve_min=0.0):
        cmd = [py, "-I", os.path.join(HERE, "build.py"), "--config", a.build_config, "--set"] + a.build_set + \
              [f"name={name}", f"budget_minutes={minutes:.2f}", f"cotrain.enabled={'true' if cotrain else 'false'}"] + extra
        if ckpt:
            cmd.append(f"ckpt={ckpt}")
        if deadline:  # build.py stops its search before final.reserve_minutes and time-boxes its verification to this
            cmd += [f"deadline={deadline:.0f}", f"final.reserve_minutes={reserve_min:.1f}"]
        return cmd

    status = {}
    for r in range(a.start_round, a.rounds):
        ckpt = a.ckpt if (r == a.start_round and a.ckpt) else (latest if os.path.exists(latest) else None)
        rem = left(final_reserve)
        bmin = min(a.build_minutes, rem / 60 / ovh / 2) if a.deadline else a.build_minutes  # leave this round's train its half
        if bmin < 1:
            log(f"round {r}: {rem / 60:.1f} min left before the final build's reserve: stopping the rounds")
            break
        log(f"== build round {r} ({bmin:.1f} search min)")
        rdl = min(time.time() + bmin * 60 * ovh, a.deadline - final_reserve) if a.deadline else 0.0
        rc = run(build(f"{base}_r{r}", bmin, a.round_build_set, ckpt, True, rdl, bmin * (ovh - 1)),
                 timeout=max(60, left(final_reserve)) if a.deadline else None)
        status[f"build_r{r}"] = rc
        if rc not in (0,):
            log(f"build round {r} exit {rc} (continuing)")
        rem = left(final_reserve)
        # the hard timeout is `grace` before the reserve (room for the SIGINT save), the PPO minutes end `train_tail` before that
        tmin = min(a.train_minutes, (rem - a.grace - a.train_tail) / 60) if a.deadline else a.train_minutes
        if tmin < 1:
            log(f"round {r}: no time left to train ({rem / 60:.1f} min)")
            break
        cmd = [py, "-I", os.path.join(ROOT, "py", "python", "train", "train.py"), "--config", a.train_config, "--set",
               f"env.extra_decks={cdir}/*.txt", f"env.extra_repeat={a.extra_repeat}", f"ppo_minutes={tmin:.2f}"] + a.train_set
        if a.train_name:
            cmd += ["--name", a.train_name]
        log(f"== train round {r} ({tmin:.1f} PPO min)")
        rc = run(cmd, timeout=max(60, left(final_reserve) - a.grace) if a.deadline else None, interrupt=True, grace=a.grace)
        status[f"train_r{r}"] = rc
        if rc not in (0, None):
            log(f"train round {r} exit {rc}")
    if a.final_minutes > 0:
        rem = left()
        fmin = min(a.final_minutes, rem / 60 / fovh) if a.deadline else a.final_minutes
        if fmin >= 0.5:
            ckpt = latest if os.path.exists(latest) else a.ckpt
            fres = (rem / 60 - fmin) if a.deadline else 0.0
            log(f"== final build ({fmin:.1f} search min, then final evaluation + verification "
                + (f"in the remaining {fres:.0f} min" if a.deadline else "") + f", ckpt {ckpt})")
            status["final"] = run(build(f"{base}_final", fmin, [], ckpt, False, (a.deadline - 30) if a.deadline else 0.0, fres),
                                  timeout=max(60, left()) if a.deadline else None)
        else:
            log(f"no time left for the final build ({rem / 60:.1f} min)")
            status["final"] = "skipped"
    log(f"done: {status}")
    return 0 if status.get("final", 0) == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
