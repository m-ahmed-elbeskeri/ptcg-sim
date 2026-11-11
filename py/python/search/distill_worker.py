"""Search-distillation worker (AlphaZero-style expert iteration): plays games with ISMCTS (`mode=is`, ismcts.py)
and writes the search's decisions as training shards for the trainer's `distill` block (train/distill.py).

    python -I py/python/search/distill_worker.py --ckpt runs/vast_next/latest.pt --decks pilot_gap.json \
        --out runs/distill/vast_next [--minutes M] [--sims 64] [--leaves 4] [--envs 64] [--gpu-duty 0.3] \
        [--refresh-ckpt-every 600]

Games. Every game seats one deck from --decks (JSON {"decks": [{"pattern": "...", "weight": w}, ...]}; patterns
match the repo-relative deck paths like env.deck_weights: fnmatch, or a substring of the file name without
wildcards; an entry is picked by weight, then one of its matching lists uniformly) in a random seat, against an
opponent deck drawn from the meta-weighted deal (env.deck_weights = --deck-weights, default
py/python/train/configs/meta_weights.json, over --deck-glob). Games are planned through the env's match queue
(ptcg_py.schedule), like arena.py / ppo.Dealer.

Who is searched (--search-seats): `both` (default) searches both seats: twice the samples per game at the same
cost per sample, the searched deck faces a search-strength opponent (more realistic outcomes), and the meta
decks' decisions are distilled too. `deck`: only the --decks seat is searched, the opponent is the raw net
(Gumbel sampling, the current checkpoint) — more games per hour for the target decks.

Recorded per searched decision (decisions with one legal move, or one distinct move, are not searched): the
observe() token arrays of the acting seat (exactly what the learner sees), the legal mask, the root visit
distribution over legal actions (temperature 1; visits of a key shared by several action indices, e.g. two
copies of a card, are split evenly over them), the search's root value, the net's root value, the seat, whether
it is the --decks seat, and, at game end, the outcome for that seat. Moves played: most visited (--play-temp 0)
or sampled from visits^(1/temp); root Dirichlet noise (--dir, --dir-eps) for exploration.

Shards: OUT/shard_<time>_<n>.npz (format: train/distill.py), written atomically (tmp + rename) every
--shard-rows finished decisions or --shard-secs seconds; the oldest are deleted beyond --max-shards files /
--max-gb. Only finished games are written (the outcome is a target).

Checkpoint: --ckpt is re-read every --refresh-ckpt-every seconds when its mtime changed (the trainer replaces
latest.pt atomically), so the search uses the current net. --decks is re-read at the same time.

GPU sharing (--gpu-duty d): the net forward time of each step is measured (NetEval: wall time of the forwards
incl. transfers) and the worker sleeps after the step so that forward time / wall time ~ d (1 = no sleeping).
OUT/STOP (newer than the process start) or --minutes ends the run cleanly (pending shard written).

Logs OUT/worker.csv every --log-every seconds: games/hour, decisions recorded, mean entropy of the visit
distributions and of the net's priors, search/net argmax agreement, measured GPU duty, checkpoint update, per
key action (--key-actions, default Seek Inspiration / Rocket Feathers / Gemstone Mimicry) on the --decks seat:
decisions where it was legal, chosen by the search, the net's argmax, mean prior / visit mass on it; and the
pilot-audit indicators (deckbuild/watch_games.pilot_metrics) of the window's finished games per archetype kind
(slowking / honchkrow / crustle, from the deck file name).
"""
import os
import sys

_HERE = os.path.dirname(os.path.abspath(__file__))
_PY = os.path.dirname(_HERE)
for _p in (os.path.join(_PY, "train"), os.path.join(_PY, "deckbuild"), _HERE, _PY):
    if _p not in sys.path:
        sys.path.insert(0, _p)

import envutil  # noqa: E402,F401  (sys.path / site set-up, ptcg_py import)

import argparse  # noqa: E402
import csv  # noqa: E402
import io  # noqa: E402
import json  # noqa: E402
import time  # noqa: E402

_T_START = time.time() - 2

import numpy as np  # noqa: E402
import torch  # noqa: E402

from distill import obs_row, prune_shards, stack_rows, write_shard  # noqa: E402
from envutil import ROOT, make_env, match_decks, ptcg_py, resolve  # noqa: E402
from ismcts import ISPUCT  # noqa: E402
from puct import NetEval  # noqa: E402

KINDS = ("slowking", "honchkrow", "crustle")


def kind_of(path):
    b = os.path.basename(path).lower()
    if "slowking" in b:
        return "slowking"
    if "honchkrow" in b:
        return "honchkrow"
    if "crustle" in b:
        return "crustle"
    return None


def read_ckpt(path, tries=5):
    """torch.load of a file the trainer may be replacing: read it into memory first (short open), retry."""
    for k in range(tries):
        try:
            with open(path, "rb") as f:
                data = f.read()
            return torch.load(io.BytesIO(data), map_location="cpu", weights_only=False)
        except Exception:  # noqa: BLE001
            if k == tries - 1:
                raise
            time.sleep(2.0)


def load_decks_file(path):
    with open(resolve(path), encoding="utf-8") as f:
        d = json.load(f)
    ents = d["decks"] if isinstance(d, dict) else d
    return [{"pattern": e["pattern"], "weight": float(e.get("weight", 1.0))} for e in ents if float(e.get("weight", 1.0)) > 0]


class Plan:
    """Search-deck entries -> deck indices of the env's (unique) deck list; opponent = uniform over the dealing list."""

    def __init__(self, env, entries, rng):
        self.env = env
        self.rng = rng
        self.paths = list(env.deck_paths)
        first = {}
        for i, p in enumerate(self.paths):
            first.setdefault(p, i)
        self.uniq = sorted(first.values())
        self.set_entries(entries)

    def set_entries(self, entries):
        ents, subs = [], []
        up = [self.paths[i] for i in self.uniq]
        for e in entries:
            ix = [self.uniq[j] for j in match_decks(up, [e["pattern"]])]
            if ix:
                ents.append(e)
                subs.append(np.asarray(ix, np.int64))
            else:
                print(f"  [decks] no deck matches {e['pattern']!r}: skipped", flush=True)
        if not ents:
            raise SystemExit("distill_worker: no --decks entry matches a deck in the env's list")
        self.entries, self.subs = ents, subs
        w = np.array([e["weight"] for e in ents], np.float64)
        self.p = w / w.sum()
        print(f"  [decks] {len(ents)} entries, {sum(len(s) for s in subs)} lists: "
              + ", ".join(f"{e['pattern']}x{len(s)}@{p:.2f}" for e, s, p in zip(ents, subs, self.p)), flush=True)

    def draw(self):
        """-> (entry index, search deck index, opponent deck index, search seat)."""
        j = int(self.rng.choice(len(self.entries), p=self.p))
        d = int(self.subs[j][self.rng.integers(0, len(self.subs[j]))])
        o = int(self.rng.integers(0, len(self.paths)))
        return j, d, o, int(self.rng.integers(0, 2))


def visit_dist(nv, keys, n):
    """Root visits over action indices (first index of each key) -> distribution over the n legal indices with a
    key's visits split evenly over every index carrying that key. None if nothing was visited."""
    pi = np.zeros(n, np.float64)
    nv = np.asarray(nv, np.float64)[:n]
    if keys is None or len(keys) < n:
        pi[:len(nv)] = nv
    else:
        groups = {}
        for i in range(n):
            groups.setdefault(int(keys[i]), []).append(i)
        for ix in groups.values():
            tot = nv[ix].sum()
            if tot > 0:
                pi[ix] = tot / len(ix)
    s = pi.sum()
    return (pi / s).astype(np.float32) if s > 0 else None


def entropy(p):
    p = p[p > 0]
    return float(-(p * np.log(p)).sum())


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--ckpt", required=True, help="trainer checkpoint, re-read when it changes")
    ap.add_argument("--decks", required=True, help='JSON {"decks": [{"pattern": ..., "weight": w}, ...]}')
    ap.add_argument("--out", required=True, help="shard folder (worker.csv, STOP)")
    ap.add_argument("--minutes", type=float, default=0.0, help="0 = until OUT/STOP")
    ap.add_argument("--sims", type=int, default=64, help="0 = baseline: the raw net plays (counters only, no shards)")
    ap.add_argument("--leaves", type=int, default=4)
    ap.add_argument("--envs", type=int, default=64)
    ap.add_argument("--gpu-duty", type=float, default=0.3)
    ap.add_argument("--refresh-ckpt-every", type=float, default=600.0)
    ap.add_argument("--search-seats", choices=["both", "deck"], default="both")
    ap.add_argument("--c", type=float, default=1.25, help="pUCT constant")
    ap.add_argument("--fpu", type=float, default=0.0)
    ap.add_argument("--dir", type=float, default=0.3, help="root Dirichlet alpha (0 = off)")
    ap.add_argument("--dir-eps", type=float, default=0.25)
    ap.add_argument("--play-temp", type=float, default=0.0, help="0: play the most visited move")
    ap.add_argument("--batch", type=int, default=256, help="max rows per net forward")
    ap.add_argument("--deck-glob", default="decks/real/**/*.txt")
    ap.add_argument("--deck-weights", default="py/python/train/configs/meta_weights.json",
                    help="meta-weighted deal for the opponent seat ('' = uniform)")
    ap.add_argument("--pool", default="data/real_cards.json")
    ap.add_argument("--shard-rows", type=int, default=4096)
    ap.add_argument("--shard-secs", type=float, default=300.0)
    ap.add_argument("--max-shards", type=int, default=400)
    ap.add_argument("--max-gb", type=float, default=4.0)
    ap.add_argument("--log-every", type=float, default=60.0)
    ap.add_argument("--key-actions", default="Seek Inspiration,Rocket Feathers,Gemstone Mimicry")
    ap.add_argument("--log-games", default=None, help="append the pilot logs of kind-tagged games (JSON lines, watch_games format)")
    ap.add_argument("--threads", type=int, default=0)
    ap.add_argument("--seed", type=int, default=0)
    ap.add_argument("--cpu", action="store_true")
    a = ap.parse_args()

    dev = torch.device("cpu" if a.cpu or not torch.cuda.is_available() else "cuda")
    os.makedirs(a.out, exist_ok=True)
    stop_file = os.path.join(a.out, "STOP")
    seed = a.seed or int(time.time()) % 100000
    rng = np.random.default_rng(seed)
    from model import build_model

    ck = read_ckpt(a.ckpt)
    ce = ck["cfg"]["env"]
    env_cfg = {"pool": a.pool, "decks": a.deck_glob, "deck_weights": a.deck_weights or None, "threads": a.threads,
               "max_tokens": ce.get("max_tokens", 112), "max_actions": ce.get("max_actions", 64)}
    env = make_env(env_cfg, n_envs=a.envs, seed=seed)
    env.set_bot(0, None)
    env.set_bot(1, None)
    model = build_model(env, ptcg_py.layout(), ck["cfg"]).to(dev)
    model.load_state_dict(ck["model"])
    model.eval()
    ck_update = int(ck.get("update") or 0)
    ck_mtime = os.path.getmtime(a.ckpt)
    del ck
    print(f"distill_worker: {a.envs} envs, {env.n_decks} dealing slots, ckpt update {ck_update}, device {dev}, "
          f"sims {a.sims} leaves {a.leaves} search {a.search_seats} duty {a.gpu_duty}", flush=True)
    net = NetEval(model, dev, max_batch=a.batch)
    pool = ptcg_py.SearchPool(env, model="env", threads=a.threads)
    search = ISPUCT(pool, net, sims=a.sims, c_puct=a.c, fpu=a.fpu, dirichlet=a.dir, dir_eps=a.dir_eps,
                    leaves=a.leaves, temp=0.0, seed=seed)
    decks_mtime = os.path.getmtime(resolve(a.decks))
    plan = Plan(env, load_decks_file(a.decks), rng)
    keys_act = [k.strip() for k in a.key_actions.split(",") if k.strip()]

    # ------------------------------------------------------------------ match queue
    plans = {}  # match id -> (entry, search seat, deck path, opponent path)
    nxt = [0]
    ahead = max(16, a.envs // 2)

    def make(n):
        out = []
        for _ in range(n):
            j, d, o, s = plan.draw()
            m = nxt[0]
            nxt[0] += 1
            plans[m] = (j, s, plan.paths[d], plan.paths[o])
            d0, d1 = (d, o) if s == 0 else (o, d)
            out.append((m, d0, d1, int(rng.integers(0, 2**62))))
        return out

    ptcg_py.schedule(env, make(a.envs + ahead), restart=True)

    # ------------------------------------------------------------------ state
    pending = {}  # match id -> list of row dicts (decisions of the running game)
    logs = {}  # match id -> pilot log rows (kind-tagged games only)
    ready = []
    shard_n = 0
    t_shard = time.perf_counter()
    t0 = time.perf_counter()
    W = {}  # window stats

    def reset_window():
        W.clear()
        W.update(games=0, decisions=0, ent=0.0, pent=0.0, agree=0, searched=0, t=time.perf_counter(), gpu=net.seconds,
                 search_s=0.0, sleep_s=0.0, steps=0, finished=[], z_target=0.0, n_target=0, rows_target=0)
        for k in keys_act:
            W[k] = [0, 0, 0, 0.0, 0.0]  # offered, search chose, net argmax, prior mass, visit mass

    reset_window()
    tot = {"games": 0, "decisions": 0, "shards": 0}
    csv_path = os.path.join(a.out, "worker.csv")
    csv_keys = None
    if os.path.exists(csv_path):
        with open(csv_path) as f:
            csv_keys = next(csv.reader(f), None)

    def log_csv():
        nonlocal csv_keys
        now = time.perf_counter()
        dt = max(now - W["t"], 1e-6)
        gpu = net.seconds - W["gpu"]
        nd = max(W["decisions"], 1)
        row = {"time": time.strftime("%Y-%m-%d %H:%M:%S"), "wall_s": now - t0, "ckpt_update": ck_update,
               "games": W["games"], "games_per_h": 3600 * W["games"] / dt, "decisions": W["decisions"],
               "decisions_per_s": W["decisions"] / dt, "decisions_total": tot["decisions"], "games_total": tot["games"],
               "shards_total": tot["shards"], "visit_entropy": W["ent"] / nd, "prior_entropy": W["pent"] / nd,
               "agree_argmax": W["agree"] / nd, "gpu_duty": gpu / dt, "gpu_s": gpu, "search_s": W["search_s"],
               "sleep_s": W["sleep_s"], "target_rows": W["rows_target"],
               "target_win": W["z_target"] / W["n_target"] if W["n_target"] else ""}
        for k in keys_act:
            off, ch, na, pm, vm = W[k]
            kk = k.lower().replace(" ", "_")
            row.update({f"{kk}_offered": off, f"{kk}_search": ch, f"{kk}_net_argmax": na,
                        f"{kk}_prior_mass": pm / off if off else "", f"{kk}_visit_mass": vm / off if off else ""})
        from watch_games import pilot_metrics

        for kind in KINDS:
            g = [x for x in W["finished"] if x["kind"] == kind]
            m = pilot_metrics(g, kind)
            for mk, mv in m.items():
                row[mk] = mv
        if csv_keys is None:
            csv_keys = list(row.keys())
            with open(csv_path, "w", newline="") as f:
                csv.writer(f).writerow(csv_keys)
        with open(csv_path, "a", newline="") as f:
            csv.writer(f).writerow([f"{row[k]:.5g}" if isinstance(row.get(k), float) else row.get(k, "") for k in csv_keys])
        ka = " ".join(f"{k}: {W[k][0]} off / {W[k][1]} search / {W[k][2]} net" for k in keys_act if W[k][0])
        print(f"[worker {now - t0:6.0f}s] games {W['games']} ({row['games_per_h']:.0f}/h) decisions {W['decisions']} "
              f"({row['decisions_per_s']:.1f}/s) H(visits) {row['visit_entropy']:.2f} H(prior) {row['prior_entropy']:.2f} "
              f"agree {row['agree_argmax']:.2f} gpu duty {row['gpu_duty']:.2f} ckpt u{ck_update} shards {tot['shards']}  {ka}",
              flush=True)
        reset_window()

    def flush(force=False):
        nonlocal ready, shard_n, t_shard
        if not ready:
            t_shard = time.perf_counter()
            return
        if not force and len(ready) < a.shard_rows and time.perf_counter() - t_shard < a.shard_secs:
            return
        shard_n += 1
        p = write_shard(a.out, stack_rows(ready), tag=f"{seed}_{shard_n:05d}")
        tot["shards"] += 1
        ready = []
        t_shard = time.perf_counter()
        gone = prune_shards(a.out, a.max_shards, a.max_gb)
        print(f"  [shard] {os.path.basename(p)} ({os.path.getsize(p) / 2**20:.1f} MB){f', pruned {gone}' if gone else ''}", flush=True)

    def stop_requested():
        try:
            return os.path.getmtime(stop_file) >= _T_START
        except OSError:
            return False

    t_refresh = time.perf_counter()
    t_log = time.perf_counter()
    gen = torch.Generator(device=dev)
    gen.manual_seed(seed + 1)
    mids = np.asarray(ptcg_py.match_ids(env))
    while True:
        now = time.perf_counter()
        if stop_requested():
            print(f"[stop file] {stop_file}", flush=True)
            break
        if a.minutes and now - t0 > 60 * a.minutes:
            break
        # ---- refresh checkpoint / decks
        if now - t_refresh > a.refresh_ckpt_every:
            t_refresh = now
            try:
                mt = os.path.getmtime(a.ckpt)
                if mt != ck_mtime:
                    ck = read_ckpt(a.ckpt)
                    model.load_state_dict(ck["model"])
                    model.eval()
                    ck_update, ck_mtime = int(ck.get("update") or 0), mt
                    del ck
                    print(f"  [ckpt] reloaded {a.ckpt} (update {ck_update})", flush=True)
                mt = os.path.getmtime(resolve(a.decks))
                if mt != decks_mtime:
                    decks_mtime = mt
                    plan.set_entries(load_decks_file(a.decks))
            except Exception as e:  # noqa: BLE001  (keep searching with the old net)
                print(f"  [refresh] failed: {type(e).__name__}: {e}", flush=True)
        # ---- one step of every env
        t_step = time.perf_counter()
        gpu_before = net.seconds
        obs = env.observe()
        n = env.n_envs
        seat = obs["seat"].astype(np.int64)
        nact = obs["n_actions"].astype(np.int64)
        act = np.zeros(n, np.int64)
        live = mids >= 0
        tgt_seat = np.full(n, -1, np.int64)
        for i in np.nonzero(live)[0]:
            p = plans.get(int(mids[i]))
            if p is not None:
                tgt_seat[i] = p[1]
        is_tgt = live & (seat == tgt_seat)
        want = live if a.search_seats == "both" else is_tgt
        if a.sims <= 0:  # baseline: the raw net plays every seat (key-action counters only, nothing recorded)
            want = np.zeros(n, bool)
        srows = np.nonzero(want & (nact > 1))[0]
        nrows = np.nonzero(live & ~want & (nact > 1))[0]
        need_hl = any(kind_of(plans[int(mids[i])][2]) for i in np.nonzero(live)[0] if int(mids[i]) in plans)
        hl = env.hidden_labels(8) if need_hl else None
        if len(srows):
            ts = time.perf_counter()
            sa, info = search.search(env, srows)
            W["search_s"] += time.perf_counter() - ts
            probs, vnet = net(obs, srows)
            for j, i in enumerate(srows):
                i = int(i)
                m = int(mids[i])
                k = int(nact[i])
                pi = visit_dist(info["visits"][j], info["root_keys"][j], k)
                if pi is None:  # one distinct move: play it, nothing to learn
                    act[i] = int(sa[j])
                    continue
                if a.play_temp > 0:
                    pv = pi.astype(np.float64) ** (1.0 / a.play_temp)
                    act[i] = int(rng.choice(k, p=pv / pv.sum()))
                else:
                    act[i] = int(sa[j])
                pr = probs[j, :k]
                r = obs_row(obs, i)
                p = plans.get(m)
                tg = bool(is_tgt[i])
                r.update(pi=pi, q=float(info["search_value"][j]), vnet=float(vnet[j]), z=0.5, seat=int(seat[i]), target=tg,
                         deck=int(p[0]) if (p is not None and tg) else -1, update=ck_update)
                pending.setdefault(m, []).append(r)
                W["decisions"] += 1
                W["ent"] += entropy(pi)
                W["pent"] += entropy(pr / max(pr.sum(), 1e-9))
                W["agree"] += int(np.argmax(pi) == np.argmax(pr))
                if tg and keys_act:
                    desc = env.describe_actions(i)
                    for kname in keys_act:
                        ix = [x for x, d in enumerate(desc[:k]) if kname in d]
                        if ix:
                            c = W[kname]
                            c[0] += 1
                            c[1] += int(act[i] in ix)
                            c[2] += int(int(np.argmax(pr)) in ix)
                            c[3] += float(pr[ix].sum())
                            c[4] += float(pi[ix].sum())
            # rows the search skipped (one distinct move) already got their action above
        if len(nrows):
            pr, _ = net(obs, nrows)
            lp = np.log(np.maximum(pr, 1e-30))
            lp[pr <= 0] = -np.inf
            g = -np.log(-np.log(rng.random(pr.shape).clip(1e-9, 1.0)))
            act[nrows] = (lp + g).argmax(1)
            if a.sims <= 0 and keys_act:
                for j, i in enumerate(nrows):
                    if not is_tgt[i]:
                        continue
                    desc = env.describe_actions(int(i))
                    k = int(nact[i])
                    for kname in keys_act:
                        ix = [x for x, d in enumerate(desc[:k]) if kname in d]
                        if ix:
                            c = W[kname]
                            c[0] += 1
                            c[1] += int(act[i] in ix)  # "search" column = the net's sampled move here
                            c[2] += int(int(np.argmax(pr[j, :k])) in ix)
                            c[3] += float(pr[j, ix].sum())
        # ---- pilot logs (kind-tagged games: both seats)
        if hl is not None:
            for i in np.nonzero(live)[0]:
                m = int(mids[i])
                p = plans.get(m)
                if p is None or not kind_of(p[2]):
                    continue
                desc = env.describe_actions(int(i))
                s_ = int(hl["seat"][i])
                mine, theirs = int(hl["my_prize_n"][i]), int(hl["opp_prize_n"][i])
                pz = (mine, theirs) if s_ == 0 else (theirs, mine)
                turn = int(round(float(obs["tok_float"][i, 0, 0]) * 50))
                ai_ = int(act[i])
                row = [turn, s_, pz[0], pz[1], desc[ai_] if ai_ < len(desc) else f"#{ai_}", len(desc)]
                if any(" attacks with " in d for d in desc):
                    row.append([d for d in desc if " attacks with " in d])
                logs.setdefault(m, []).append(row)
        # ---- step
        k_pend = ahead - ptcg_py.pending(env)
        if k_pend > 0:
            ptcg_py.schedule(env, make(k_pend), restart=False)
        out = env.step(act)
        W["steps"] += 1
        for i in np.nonzero(out["done"] & live)[0]:
            m = int(mids[i])
            w = int(out["winner"][i])
            rows = pending.pop(m, [])
            p = plans.pop(m, None)
            for r in rows:
                r["z"] = 0.5 if w == 2 else float(w == r["seat"])
                if r["target"]:
                    W["rows_target"] += 1
            ready.extend(rows)
            W["games"] += 1
            tot["games"] += 1
            tot["decisions"] += len(rows)
            if p is not None:
                W["n_target"] += 1
                W["z_target"] += 0.5 if w == 2 else float(w == p[1])
                lg = logs.pop(m, None)
                kd = kind_of(p[2])
                if kd and lg is not None:
                    gm = dict(kind=kd, a_seat=p[1], winner=w, a_won=int(w == p[1]), turns=int(out["turns"][i]), log=lg)
                    W["finished"].append(gm)
                    if a.log_games:
                        with open(a.log_games, "a", encoding="utf-8") as f:
                            f.write(json.dumps(dict(gm, deck=os.path.basename(p[2]), opp=os.path.basename(p[3]), ckpt_update=ck_update),
                                               ensure_ascii=False) + "\n")
        for m in [m for m in pending if m not in plans]:  # unplanned / lost games
            pending.pop(m, None)
        mids = np.asarray(ptcg_py.match_ids(env))
        flush()
        # ---- GPU duty: sleep so that forward time / wall time ~ duty
        gpu_dt = net.seconds - gpu_before
        step_dt = time.perf_counter() - t_step
        if 0 < a.gpu_duty < 1 and gpu_dt > 0:
            sl = gpu_dt / a.gpu_duty - step_dt
            if sl > 0:
                time.sleep(min(sl, 5.0))
                W["sleep_s"] += min(sl, 5.0)
        if time.perf_counter() - t_log > a.log_every:
            t_log = time.perf_counter()
            log_csv()
    flush(force=True)
    log_csv()
    ptcg_py.unschedule(env)
    print(f"distill_worker done: {tot['games']} games, {tot['decisions']} decisions, {tot['shards']} shards, "
          f"{(time.perf_counter() - t0) / 60:.1f} min", flush=True)


if __name__ == "__main__":
    main()
