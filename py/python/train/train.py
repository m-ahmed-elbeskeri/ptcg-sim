"""PTCG trainer CLI: behaviour-cloning warm start -> PPO over a league, periodic eval, CSV logs,
rotating checkpoints, resume, graceful Ctrl-C.

    python -I py/python/train/train.py --config py/python/train/configs/smoke.yaml
    python -I py/python/train/train.py --config py/python/train/configs/long.yaml        # resumes runs/long
    python -I py/python/train/train.py --config ... --fresh                               # ignore old checkpoint

Run directory: py/python/train/runs/<name>/ with latest.pt (+ prev.pt, best.pt), train.csv, eval.csv.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))  # python -I drops the script dir
import envutil  # noqa: F401,E402

import argparse  # noqa: E402
import copy  # noqa: E402
import csv  # noqa: E402
import json  # noqa: E402
import math  # noqa: E402
import signal  # noqa: E402
import time  # noqa: E402

_T_START = time.time() - 2  # process start: a runs/<name>/STOP file older than this is stale (ignored)

import numpy as np  # noqa: E402
import torch  # noqa: E402

from envutil import LAYOUT, make_env  # noqa: E402
from evaluate import evaluate, fmt  # noqa: E402
from league import SNAP, League  # noqa: E402
from model import build_model, n_params  # noqa: E402
from ppo import Dealer, Runner, update  # noqa: E402
from warmstart import bc_step, make_bc_runner  # noqa: E402

HERE = os.path.dirname(os.path.abspath(__file__))

DEFAULTS = {
    "name": "default",
    "seed": 0,
    "amp": "bf16",
    "env": {"pool": "data/real_cards.json", "decks": "decks/real/**/*.txt", "n_envs": 512, "threads": 0,
            "max_tokens": 112, "max_actions": 64},
    "model": {"d": 192, "layers": 4, "heads": 6, "ff": 512},
    "optim": {"lr": 3e-4, "lr_min": 3e-5, "warmup_updates": 20, "weight_decay": 0.01, "betas": [0.9, 0.99]},
    "bc": {"updates": 0, "minutes": 0, "epochs": 2, "rollout_len": 32, "self": 0.5, "bots": {"heuristic": 0.5},
           "teacher": "heuristic", "teacher_temp": 1.0, "lr": 5e-4},
    "ppo": {"rollout_len": 32, "epochs": 2, "minibatch": 512, "lam": 0.95, "clip": 0.2, "vf_coef": 1.0,
            "aux_coef": 0.1, "deck_target": "list", "buffer": "gpu", "cuda_graphs": True, "sort_chunk": 8, "ent_start": 0.01, "ent_end": 0.002, "grad_clip": 1.0, "target_kl": 0.05},
    "league": {"self": 0.5, "snapshots": 0.3, "bots": {"heuristic": 0.15, "greedy:1": 0.03, "random": 0.02},
               "max_snapshots": 8, "pfsp_pow": 2.0, "snapshot_every": 10,
               # exploiter snapshots from exploit.py (off: weight 0). dir: relative to py/python/train or absolute
               "exploiters": {"dir": None, "weight": 0.0, "refresh": 10, "max": 8}},
    "ppo_updates": 1000,
    "ppo_minutes": 0,
    "ppo_stop_at": 0,  # >0: stop PPO after this many updates without changing the LR / entropy schedule
    "eval": {"every": 25, "games": 256, "envs": 256, "opponents": ["heuristic", "random"], "at_start": True},
    "ckpt_every": 10,
    "log_every": 1,
}


# ppo.compile: auto | true | false -- torch.compile of the rollout forward / train step (ppo.Compiler); off = the old paths
DEFAULTS["ppo"].setdefault("compile", False)
# Go-Explore restarts (restarts.py): prob 0 = off (the old paths exactly); present so `--set restarts.prob=0.15` works
DEFAULTS["restarts"] = {"prob": 0.0}


def deep_merge(a, b):
    out = copy.deepcopy(a)
    for k, v in b.items():
        if isinstance(v, dict) and isinstance(out.get(k), dict) and k not in ("bots",):
            out[k] = deep_merge(out[k], v)
        else:
            out[k] = v
    return out


def load_config(path):
    with open(path) as f:
        if path.endswith((".yaml", ".yml")):
            import yaml

            user = yaml.safe_load(f) or {}
        else:
            user = json.load(f)
    return deep_merge(DEFAULTS, user)


class CSVLog:
    def __init__(self, path):
        self.path = path
        self.keys = None
        if os.path.exists(path):
            with open(path) as f:
                r = csv.reader(f)
                self.keys = next(r, None)

    def write(self, row):
        if self.keys is not None and any(k not in self.keys for k in row):
            self._extend([k for k in row if k not in self.keys])
        if self.keys is None:
            self.keys = list(row.keys())
            with open(self.path, "w", newline="") as f:
                csv.writer(f).writerow(self.keys)
        with open(self.path, "a", newline="") as f:
            csv.writer(f).writerow([_fmtv(row.get(k, "")) for k in self.keys])

    def _extend(self, new):
        """New columns (e.g. distill_* on a resumed run): rewrite the file once with the wider header."""
        try:
            with open(self.path, newline="") as f:
                rows = list(csv.reader(f))
        except OSError:
            rows = []
        self.keys = self.keys + new
        tmp = self.path + ".tmp"
        with open(tmp, "w", newline="") as f:
            w = csv.writer(f)
            w.writerow(self.keys)
            for r in rows[1:]:
                w.writerow(r + [""] * (len(self.keys) - len(r)))
        os.replace(tmp, self.path)


def _fmtv(v):
    if isinstance(v, float):
        return f"{v:.5g}"
    return v


def lr_at(cfg, u, total):
    o = cfg["optim"]
    if u < o["warmup_updates"]:
        return o["lr"] * (u + 1) / o["warmup_updates"]
    p = min(1.0, (u - o["warmup_updates"]) / max(1, total - o["warmup_updates"]))
    return o["lr_min"] + 0.5 * (o["lr"] - o["lr_min"]) * (1 + math.cos(math.pi * p))


def make_optimizer(model, o, dev):
    """AdamW; on CUDA fused + capturable with a device-tensor lr, so ppo.TrainGraphs can capture it."""
    if dev.type == "cuda":
        return torch.optim.AdamW(model.parameters(), lr=torch.tensor(float(o["lr"]), device=dev), weight_decay=o["weight_decay"],
                                 betas=tuple(o["betas"]), fused=True, capturable=True)
    return torch.optim.AdamW(model.parameters(), lr=o["lr"], weight_decay=o["weight_decay"], betas=tuple(o["betas"]))


def save(path, state):
    tmp = path + ".tmp"
    torch.save(state, tmp)
    if os.path.exists(path):
        prev = os.path.join(os.path.dirname(path), "prev.pt")
        if os.path.exists(prev):
            os.remove(prev)
        os.replace(path, prev)
    os.replace(tmp, path)


def main_with(cfg, resume=True):
    torch.manual_seed(cfg["seed"])
    np.random.seed(cfg["seed"])
    dev = torch.device("cuda" if torch.cuda.is_available() else "cpu")
    if dev.type == "cuda":
        torch.backends.cuda.matmul.allow_tf32 = True
        torch.backends.cudnn.allow_tf32 = True
    run = os.path.join(HERE, "runs", cfg["name"])
    os.makedirs(run, exist_ok=True)
    with open(os.path.join(run, "config.json"), "w") as f:
        json.dump(cfg, f, indent=1)

    env = make_env(cfg["env"], seed=cfg["seed"])
    print(f"env: {env.n_envs} envs, {env.n_decks} decks ({len(env.deck_errors)} skipped), {env.n_cards} cards, "
          f"T={env.max_tokens} A={env.max_actions}")
    model = build_model(env, LAYOUT, cfg).to(dev)
    print(f"model: {n_params(model) / 1e6:.2f}M params  {cfg['model']}")
    o = cfg["optim"]
    opt = make_optimizer(model, o, dev)
    lc = dict(cfg["league"], seed=cfg["seed"])
    ex = dict(lc.get("exploiters") or {})
    if ex.get("dir") and not os.path.isabs(ex["dir"]):
        ex["dir"] = os.path.join(HERE, ex["dir"])
    lc["exploiters"] = ex
    league = League(lc)
    st = {"phase": "bc", "bc_update": 0, "update": 0, "env_steps": 0, "best": -1.0, "wall": 0.0}
    latest = os.path.join(run, "latest.pt")
    if resume and os.path.exists(latest):
        ck = torch.load(latest, map_location="cpu", weights_only=False)
        model.load_state_dict(ck["model"])
        opt.load_state_dict(ck["opt"])
        league.load_state_dict(ck["league"])
        st.update(ck["state"])
        print(f"resumed {latest}: phase {st['phase']} bc_update {st['bc_update']} update {st['update']} env_steps {st['env_steps']:,}")

    def checkpoint(path=latest):
        save(path, {"model": model.state_dict(), "opt": opt.state_dict(), "league": league.state_dict(),
                    "state": st, "cfg": cfg, "update": st["update"], "env_steps": st["env_steps"]})

    stop = {"flag": False}

    def on_sigint(sig, frm):
        if stop["flag"]:
            raise KeyboardInterrupt
        print("\n[ctrl-c] finishing this update, saving and exiting (press again to abort)", flush=True)
        stop["flag"] = True

    signal.signal(signal.SIGINT, on_sigint)
    # a file runs/<name>/STOP acts like Ctrl-C (checked once per update): tools/vast/day.sh's portable clean stop
    stop_file = os.path.join(run, "STOP")
    t_proc = _T_START

    def stop_requested():
        try:
            return os.path.getmtime(stop_file) >= t_proc
        except OSError:
            return False
    tlog = CSVLog(os.path.join(run, "train.csv"))
    elog = CSVLog(os.path.join(run, "eval.csv"))
    # bot evals ignore env.deck_weights (unless eval.deck_weights: true; extra_decks still apply as before), so eval.csv
    # stays comparable across runs whose training deal differs
    eval_env = cfg["env"] if cfg["eval"].get("deck_weights") else {k: v for k, v in cfg["env"].items() if k != "deck_weights"}

    def run_eval(tag):
        ec = cfg["eval"]
        res = {}
        for opp in ec["opponents"]:
            r = evaluate(model, eval_env, opp, games=ec["games"], n_envs=ec["envs"], device=dev, seed=10_000 + st["update"])
            print(f"  [eval {tag}] {fmt(r)}", flush=True)
            elog.write({"tag": tag, "phase": st["phase"], "update": st["update"], "bc_update": st["bc_update"],
                        "env_steps": st["env_steps"], "opponent": opp, "win": r["win"], "lo": r["lo"], "hi": r["hi"],
                        "games": r["games"], "seat0": r["win_seat0"], "seat1": r["win_seat1"], "turns": r["mean_turns"]})
            res[opp] = r["win"]
        run_behaviour(tag)
        model.train()
        return res

    bh = {"ev": None, "last": None}
    blog = CSVLog(os.path.join(run, "behaviour.csv"))

    def run_behaviour(tag):
        """Pilot-audit indicators (behaviour.py) at an eval, if eval.behaviour is configured (off by default)."""
        bc_ = cfg["eval"].get("behaviour") or {}
        if not bc_ or not bc_.get("games", 24) or bc_.get("enabled", True) is False:
            return
        every = int(bc_.get("every", 0) or 0)
        if every and bh["last"] is not None and st["update"] - bh["last"] < every and tag != "final":
            return
        bh["last"] = st["update"]
        try:
            from behaviour import BehaviourEval, summary

            if bh["ev"] is None:
                bh["ev"] = BehaviourEval(bc_, cfg["env"], dev, seed=cfg["seed"] + 77)
            row = bh["ev"].run(model, seed=st["update"])
        except Exception as e:  # noqa: BLE001  (metrics must never kill a paid run)
            print(f"  [behaviour {tag}] failed: {type(e).__name__}: {e}", flush=True)
            return
        blog.write({"tag": tag, "update": st["update"], "env_steps": st["env_steps"], **row})
        print(f"  [behaviour {tag}] {summary(row)} ({row['behaviour_s']:.0f}s)", flush=True)

    if cfg["eval"].get("at_start") and st["phase"] == "bc" and st["bc_update"] == 0:
        run_eval("init")

    t_start = time.perf_counter()
    wall0 = st["wall"]

    def log_row(phase, u, s, runner):
        res, turns = runner.pop_results()
        by = {}
        for lab, sc in res:
            by.setdefault(lab, []).append(sc)
        row = {"phase": phase, "update": u, "env_steps": st["env_steps"], "wall_s": st["wall"],
               "sps": s["sps"], "t_collect": s["t_collect"], "t_env": s["t_env"], "t_train": s["t_train"],
               "games": len(turns), "turns": float(np.mean(turns)) if turns else 0.0,
               "vram_mb": torch.cuda.max_memory_allocated() / 2**20 if dev.type == "cuda" else 0.0}
        for k in ("loss", "pg", "v", "ent", "kl_or_acc", "clipfrac", "aux_verb", "aux_card", "aux_hand", "aux_deck", "gnorm", "ev", "lr", "minibatches"):
            row[k] = s.get(k, 0.0)
        bot_labs = ["bot:heuristic", "bot:random", "bot:greedy:1"]
        if league.adaptive is not None:  # new runs: every league bot's win rate + the live category shares
            bot_labs += [f"bot:{b}" for b in league.bots if f"bot:{b}" not in bot_labs]
        for lab in bot_labs:
            sc = by.get(lab, [])
            row["wr_" + lab[4:]] = float(np.mean(sc)) if sc else ""
        if league.adaptive is not None:
            for k, v in league.shares().items():
                row["share_" + k.replace("bot:", "")] = v
        sn = [x for k, v in by.items() if k.startswith("snap:") for x in v]
        row["wr_snap"] = float(np.mean(sn)) if sn else ""
        if league.exp_dir:
            ex = [x for k, v in by.items() if k.startswith("exp:") for x in v]
            row["wr_exp"] = float(np.mean(ex)) if ex else ""
            # learner's win rate vs the exploiters of each deck-rule tag (league.deck_rule_tags: fixed csv columns)
            tags = cfg["league"].get("deck_rule_tags") or []
            if tags:
                per = {t: [] for t in tags}
                for k, v in by.items():
                    if k.startswith("exp:"):
                        r = league.deck_rule(SNAP, int(k[4:]))
                        t = (r or {}).get("tag", "main")
                        if t in per:
                            per[t].extend(v)
                for t, v in per.items():
                    row["wr_exp_" + t] = float(np.mean(v)) if v else ""
        for k, v in s.items():  # search distillation (distill.py), when on
            if k.startswith("distill_"):
                row[k] = v
        for k in ("lam", "restart_frac", "archive_size", "cells", "cells_seen", "mean_surprise"):  # when on
            if k in s:
                row[k] = s[k]
        tlog.write(row)
        if u % cfg["log_every"] == 0:
            wr = " ".join(f"{k[3:]}={row[k]:.2f}" for k in row if k.startswith("wr_") and row[k] != "")
            print(f"[{phase} {u:4d}] steps {st['env_steps'] / 1e6:7.2f}M  {s['sps']:6.0f} sps  coll {s['t_collect']:.1f}s "
                  f"(env {s['t_env']:.1f}s) train {s['t_train']:.1f}s  loss {s['loss']:.3f} pg {s['pg']:.3f} v {s['v']:.3f} "
                  f"ent {s['ent']:.2f} {'acc' if phase == 'bc' else 'kl'} {s['kl_or_acc']:.3f} ev {s['ev']:.2f} "
                  f"aux {s['aux_verb']:.2f}/{s['aux_card']:.2f}/{s['aux_hand']:.2f}/{s['aux_deck']:.2f}  "
                  f"vram {row['vram_mb']:.0f}MB  games {row['games']} turns {row['turns']:.1f}  {wr}", flush=True)
            if "archive_size" in row:
                print(f"  [restarts] frac {row['restart_frac']:.3f} archive {row['archive_size']} cells {row['cells']} "
                      f"(seen {row['cells_seen']}) surprise {row['mean_surprise']:.3f}" + (f" lam {row['lam']:.4f}" if "lam" in row else ""), flush=True)
            dl = getattr(runner, "dealer", None)
            if dl is not None and getattr(dl, "focus", None):
                print(f"  [focus] dealt {dl.dealt}: " + " ".join(f"{k}={v}" for k, v in dl.focused.items()), flush=True)

    # ------------------------------------------------------------------ BC warm start
    bc = cfg["bc"]
    if st["phase"] == "bc":
        if bc["updates"] > 0 or bc.get("minutes", 0) > 0:
            runner = make_bc_runner(env, model, dev, cfg)
            t_bc = time.perf_counter()
            while not stop["flag"]:
                if bc["updates"] and st["bc_update"] >= bc["updates"]:
                    break
                if bc.get("minutes") and time.perf_counter() - t_bc > 60 * bc["minutes"]:
                    break
                lr = bc.get("lr", o["lr"]) * min(1.0, (st["bc_update"] + 1) / 5)
                s = bc_step(runner, model, opt, cfg, lr)
                s["lr"] = lr
                s["sps"] = runner.N * runner.cfg["rollout_len"] / s["t_total"]
                st["env_steps"] += runner.N * runner.cfg["rollout_len"]
                st["bc_update"] += 1
                st["wall"] = wall0 + time.perf_counter() - t_start
                log_row("bc", st["bc_update"], s, runner)
                if st["bc_update"] % cfg["ckpt_every"] == 0:
                    checkpoint()
            del runner
            torch.cuda.empty_cache()
            if not stop["flag"]:
                run_eval("bc")
        if not stop["flag"]:
            st["phase"] = "ppo"
            league.add_snapshot(model, 0)
            checkpoint()

    # ------------------------------------------------------------------ PPO
    want_ppo = cfg["ppo_updates"] > st["update"] or cfg.get("ppo_minutes", 0) > 0
    if st["phase"] == "ppo" and not stop["flag"] and want_ppo:
        if not league.snaps:
            league.add_snapshot(model, st["update"])
        if league.exp_dir:
            league.refresh_exploiters(model)
        dealer = None
        if cfg["league"].get("deck_rules"):  # honour exploiters' deck rules (off by default: random decks)
            dealer = Dealer(env, league, rule_fn=league.deck_rule, seed=cfg["seed"] + st["update"],
                            focus=cfg["league"].get("focus"))
        # Go-Explore restarts (restarts.py): off unless the config has a `restarts` block with prob > 0
        from restarts import lam_at, make_restarts

        restarts = make_restarts(cfg.get("restarts"), env, seed=cfg["seed"] + st["update"])
        runner = Runner(env, model, league, dev, cfg["ppo"], dealer=dealer, restarts=restarts)
        # ---- search distillation (distill.py): off unless the config has a `distill` block with a dir
        from distill import make_distiller

        distiller = make_distiller(cfg, HERE, dev)
        pc = cfg["ppo"]
        total = cfg["ppo_updates"]
        t_ppo = time.perf_counter()
        last_eval = st["update"]
        while not stop["flag"]:
            if stop_requested():
                print(f"[stop file] {stop_file}: saving and exiting", flush=True)
                stop["flag"] = True
                break
            if total and st["update"] >= total:
                break
            if cfg.get("ppo_stop_at") and st["update"] >= cfg["ppo_stop_at"]:  # stop early, schedule unchanged
                break
            if cfg.get("ppo_minutes") and time.perf_counter() - t_ppo > 60 * cfg["ppo_minutes"]:
                break
            u = st["update"]
            frac = min(1.0, u / max(1, total))
            ent = pc["ent_start"] + (pc["ent_end"] - pc["ent_start"]) * frac
            lr = lr_at(cfg, u, total)
            t0 = time.perf_counter()
            c = runner.collect("ppo")
            lam = lam_at(pc, u)  # ppo.lam, or ppo.lam_schedule (restarts.lam_at)
            adv, ret = runner.gae(lam)
            t1 = time.perf_counter()
            s = update(model, opt, runner, adv, ret, pc, "ppo", ent, lr)
            s.update(c)
            s["t_train"] = time.perf_counter() - t1
            if distiller is not None:  # one extra eager optimizer step on search targets (distill.py)
                s.update(distiller.step(model, opt, pc, runner.amp, st["update"]))
            s["lr"] = lr
            if pc.get("lam_schedule"):
                s["lam"] = lam
            s["sps"] = runner.N * pc["rollout_len"] / (time.perf_counter() - t0)
            st["env_steps"] += runner.N * pc["rollout_len"]
            st["update"] += 1
            st["wall"] = wall0 + time.perf_counter() - t_start
            log_row("ppo", st["update"], s, runner)
            if st["update"] % cfg["league"]["snapshot_every"] == 0:
                league.add_snapshot(model, st["update"])
                print(f"  [league] snapshot @ {st['update']}  {league.summary()}", flush=True)
            if league.exp_dir and st["update"] % league.exp_refresh == 0 and league.refresh_exploiters(model):
                print(f"  [league] exploiters: {len(league.exps)} live  {league.summary()}", flush=True)
            if st["update"] % cfg["ckpt_every"] == 0:
                checkpoint()
            if cfg["eval"]["every"] and st["update"] - last_eval >= cfg["eval"]["every"]:
                last_eval = st["update"]
                res = run_eval(f"u{st['update']}")
                h = res.get("heuristic", -1)
                if h > st["best"]:
                    st["best"] = h
                    checkpoint(os.path.join(run, "best.pt"))
        del runner
    checkpoint()
    if not stop["flag"]:
        run_eval("final")
        checkpoint()
    print(f"saved {latest}  (wall {st['wall'] / 60:.1f} min, env steps {st['env_steps']:,})")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--config", required=True)
    ap.add_argument("--fresh", action="store_true", help="don't resume from runs/<name>/latest.pt")
    ap.add_argument("--name", default=None)
    ap.add_argument("--set", nargs="*", default=[], help="overrides like ppo.minibatch=256 env.n_envs=256")
    a = ap.parse_args()
    cfg = load_config(a.config)
    if a.name:
        cfg["name"] = a.name
    for kv in a.set:
        k, v = kv.split("=", 1)
        d = cfg
        ks = k.split(".")
        for kk in ks[:-1]:
            d = d[kk]
        try:
            v = json.loads(v)
        except json.JSONDecodeError:
            pass
        d[ks[-1]] = v
    main_with(cfg, resume=not a.fresh)


if __name__ == "__main__":
    main()
