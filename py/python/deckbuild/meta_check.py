"""Meta check: does the trained pilot's judgement of decks match real tournament results?

    python -I py/python/deckbuild/meta_check.py real                       # real metrics only (no GPU)
    python -I py/python/deckbuild/meta_check.py play --ckpt X.pt --units 32  # net round-robin (resumable)
    python -I py/python/deckbuild/meta_check.py play --ckpt X.pt --pilot "search:CKPT,mode=is,sims=16,leaves=4,batch=256" \
        --tag search --top 5 --lists 1 --units 4
    python -I py/python/deckbuild/meta_check.py report                      # analysis + report tables

Real side (decks/limitless/<t>/NN_<Archetype>.json): only tournaments of the format the simulator plays (>= 50%
of the lists converted to decks/real/<t>/*.txt by tools/build_pool.py; the others are a different card pool).
Limitless only publishes the top cut (top 64 / 32 / ~25 lists), so every metric is relative to the published
lists of the same tournament:
    share        = lists of archetype / all published lists
    top8_share   = top-8 finishes of archetype / all top-8 finishes
    conversion   = top8_share / share      (1 = as many top-8s as its presence in the cut predicts)
    pct          = mean placing percentile inside the published cut, (rank - 0.5) / n_published (0 = 1st)
    wins         = 1st places
Bot side: N archetypes x L representative lists, every list vs every list (mirrors and self-pairs included),
`units` paired seeds per list pair, each seed played in both seats (deck a in seat 0 then in seat 1) with
the network piloting both seats. Archetype-vs-archetype cells pool all list pairs.
"""
import argparse
import collections
import csv
import glob
import json
import os
import re
import sys
import site
import time

_HERE = os.path.dirname(os.path.abspath(__file__))
for _p in (os.path.join(os.path.dirname(_HERE), "train"), os.path.join(os.path.dirname(_HERE), "search"), _HERE):
    if _p not in sys.path:
        sys.path.insert(0, _p)
if site.getusersitepackages() not in sys.path:  # python -I safe (same as train/envutil.py)
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402

ROOT = os.path.abspath(os.path.join(_HERE, "..", "..", ".."))
OUT = os.path.join(ROOT, "decks", "meta_check")
_M64 = (1 << 64) - 1


def mix(*xs):
    h = 0x9E3779B97F4A7C15
    for x in xs:
        h = (h ^ (int(x) & _M64)) * 0xBF58476D1CE4E5B9 & _M64
        h ^= h >> 31
        h = h * 0x94D049BB133111EB & _M64
        h ^= h >> 29
    return h >> 1


# ------------------------------------------------------------------------------------------- real metrics
def load_real(min_conv=0.5):
    """-> (rows, tournaments_used, tournaments_skipped). row: tourn, placing, rank, n, archetype, json, txt|None"""
    rows, used, skipped = [], [], []
    for t in sorted(glob.glob(os.path.join(ROOT, "decks", "limitless", "*", ""))):
        tid = os.path.basename(os.path.dirname(t))
        fs = sorted(glob.glob(os.path.join(t, "[0-9]*.json")))
        if not fs:
            continue
        conv = [os.path.join(ROOT, "decks", "real", tid, os.path.basename(f)[:-5] + ".txt") for f in fs]
        n_conv = sum(os.path.exists(c) for c in conv)
        if n_conv < min_conv * len(fs):
            skipped.append((tid, len(fs), n_conv))
            continue
        used.append((tid, len(fs), n_conv))
        recs = []
        for f, c in zip(fs, conv):
            d = json.load(open(f, encoding="utf-8"))
            arch = re.match(r"\d+_(.*)\.json", os.path.basename(f)).group(1)
            recs.append((int(d["placing"]), arch, f, c if os.path.exists(c) else None))
        recs.sort()
        for r, (pl, arch, f, c) in enumerate(recs):
            rows.append(dict(tourn=tid, placing=pl, rank=r + 1, n=len(recs), arch=arch, json=f, txt=c))
    return rows, used, skipped


def real_metrics(rows, tourns=None):
    """archetype -> dict(n, share, top8, top8_share, conversion, pct, wins). tourns: optional multiset (bootstrap)."""
    by_t = collections.defaultdict(list)
    for r in rows:
        by_t[r["tourn"]].append(r)
    ts = tourns if tourns is not None else sorted(by_t)
    n = collections.Counter()
    t8 = collections.Counter()
    t16 = collections.Counter()
    w = collections.Counter()
    pct = collections.defaultdict(float)
    e8 = collections.defaultdict(float)
    N = T8 = T16 = 0
    for t in ts:
        k8 = sum(r["placing"] <= 8 for r in by_t[t]) / len(by_t[t])  # P(top 8) of a random published list here
        for r in by_t[t]:
            e8[r["arch"]] += k8
            a = r["arch"]
            n[a] += 1
            N += 1
            pct[a] += (r["rank"] - 0.5) / r["n"]
            if r["placing"] <= 8:
                t8[a] += 1
                T8 += 1
            if r["placing"] <= 16:
                t16[a] += 1
                T16 += 1
            if r["placing"] == 1:
                w[a] += 1
    out = {}
    for a in n:
        share = n[a] / N
        out[a] = dict(n=n[a], share=share, top8=t8[a], top8_share=t8[a] / max(T8, 1),
                      conversion=(t8[a] / max(T8, 1)) / share,
                      conversion16=(t16[a] / max(T16, 1)) / share, pct=pct[a] / n[a], wins=w[a],
                      exp_top8=e8[a])
    return out


def top8_pvalue(k, mu):
    """Two-sided Poisson p-value of k top-8 finishes when mu are expected from presence alone."""
    from scipy.stats import poisson

    lo, hi = poisson.cdf(k, mu), poisson.sf(k - 1, mu)
    return float(min(1.0, 2 * min(lo, hi)))


# ------------------------------------------------------------------------------------------- selection
def select(rows, top, lists, min_lists, dt):
    """Most-played archetypes (>= min_lists lists) and `lists` representative lists each: best placing percentile
    first (ties: newer tournament), distinct card multisets, at most one per tournament where possible."""
    m = real_metrics(rows)
    archs = [a for a in sorted(m, key=lambda a: (-m[a]["n"], a)) if m[a]["n"] >= min_lists]
    sel = []
    for a in archs:
        cand = [r for r in rows if r["arch"] == a and r["txt"]]
        cand.sort(key=lambda r: ((r["rank"] - 0.5) / r["n"], -int(r["tourn"])))
        picked, seen, tseen = [], set(), set()
        for pass_ in (0, 1):
            for r in cand:
                if len(picked) >= lists:
                    break
                cards = sorted(dt.load(r["txt"]))
                key = tuple(cards)
                if key in seen or (pass_ == 0 and r["tourn"] in tseen):
                    continue
                seen.add(key)
                tseen.add(r["tourn"])
                picked.append(dict(arch=a, name=f"{a} {r['tourn']}/{r['placing']:02d}", path=r["txt"], cards=cards))
        if len(picked) >= min(2, lists):
            sel.append((a, picked))
        if len(sel) >= top:
            break
    return sel


# ------------------------------------------------------------------------------------------- playing
def play(args):
    import torch

    from arena import Arena
    from envutil import ptcg_py

    rows, _, _ = load_real()
    pool = os.path.join(ROOT, "data", "real_cards.json")
    dt = ptcg_py.DeckTools(pool)
    sel = select(rows, args.top, args.lists, args.min_lists, dt)
    decks, meta = [], []
    for a, picked in sel:
        for p in picked:
            decks.append(p["cards"])
            meta.append(dict(arch=a, name=p["name"], path=os.path.relpath(p["path"], ROOT).replace("\\", "/")))
    L = len(decks)
    pairs = [(i, j) for i in range(L) for j in range(i, L)
             if not (args.cross_only and meta[i]["arch"] == meta[j]["arch"])]
    os.makedirs(OUT, exist_ok=True)
    res_path = os.path.join(OUT, f"games_{args.tag}.npz")
    info_path = os.path.join(OUT, f"lists_{args.tag}.json")
    res = np.full((len(pairs), args.units, 2), -1, np.int8)  # winner seat; [:, k, 0]: i in seat 0, [:, k, 1]: j in seat 0
    if os.path.exists(res_path):
        old = np.load(res_path)["res"]
        if old.shape[0] == len(pairs):
            u = min(old.shape[1], args.units)
            res[:, :u] = old[:, :u]
            print(f"resumed {res_path}: {int((res >= 0).sum())} games")
    arena = Arena(pool, args.ckpt, meta[0]["path"] if os.path.isabs(meta[0]["path"]) else os.path.join(ROOT, meta[0]["path"]),
                  n_envs=args.envs, threads=args.threads, seed=args.seed, max_batch=args.max_batch)
    upd = arena.ckpt_update
    json.dump(dict(ckpt=args.ckpt, update=upd, pilot=args.pilot, units=args.units, seed=args.seed,
                   lists=meta, pairs=pairs), open(info_path, "w", encoding="utf-8"), indent=1)
    print(f"{len(sel)} archetypes, {L} lists, {len(pairs)} list pairs, {args.units} units -> "
          f"{len(pairs) * args.units * 2} games; ckpt update {upd}; pilot {args.pilot}", flush=True)
    t_start = time.perf_counter()
    for k in range(args.units):
        todo = [pi for pi in range(len(pairs)) if (res[pi, k] < 0).any()]
        if not todo:
            continue
        s = mix(args.seed, 0x3E7A, k)  # the same deal seed for every list pair in unit k
        matches = []
        for pi in todo:
            i, j = pairs[pi]
            matches.append((i, j, s))
            matches.append((j, i, s))
        t0 = time.perf_counter()
        w = arena.run(decks, matches, pilot=args.pilot, log_every=args.log_every, label=f"unit {k}")
        for n_, pi in enumerate(todo):
            res[pi, k, 0] = w[2 * n_]
            res[pi, k, 1] = w[2 * n_ + 1]
        np.savez_compressed(res_path, res=res)
        dt_ = time.perf_counter() - t0
        print(f"unit {k + 1}/{args.units}: {len(matches)} games in {dt_:.0f}s ({len(matches) / dt_:.1f} games/s), "
              f"total {time.perf_counter() - t_start:.0f}s", flush=True)
        if args.minutes and time.perf_counter() - t_start > args.minutes * 60:
            print(f"time budget reached after unit {k + 1}", flush=True)
            break
    del arena
    torch.cuda.empty_cache()


# ------------------------------------------------------------------------------------------- analysis
def load_games(tag):
    p = os.path.join(OUT, f"games_{tag}.npz")
    if not os.path.exists(p):
        return None
    info = json.load(open(os.path.join(OUT, f"lists_{tag}.json"), encoding="utf-8"))
    res = np.load(p)["res"]
    return info, res


def points(res_pk):
    """res_pk[..., 2] winner seats -> (points of the first list i, games). seat of i: 0 in game 0, 1 in game 1."""
    g0, g1 = res_pk[..., 0], res_pk[..., 1]
    p = np.where(g0 == 2, 0.5, (g0 == 0).astype(float)) * (g0 >= 0) + np.where(g1 == 2, 0.5, (g1 == 1).astype(float)) * (g1 >= 0)
    return p.sum(), int((g0 >= 0).sum() + (g1 >= 0).sum())


def arch_matrix(info, res):
    lists = info["lists"]
    archs = list(dict.fromkeys(m["arch"] for m in lists))
    ai = {a: n for n, a in enumerate(archs)}
    A = len(archs)
    P = np.zeros((A, A))
    G = np.zeros((A, A))
    Ll = len(lists)
    LP = np.zeros((Ll, Ll))
    LG = np.zeros((Ll, Ll))
    for pi, (i, j) in enumerate(info["pairs"]):
        p, g = points(res[pi])
        LP[i, j] += p
        LG[i, j] += g
        if i != j:
            LP[j, i] += g - p
            LG[j, i] += g
        a, b = ai[lists[i]["arch"]], ai[lists[j]["arch"]]
        P[a, b] += p
        G[a, b] += g
        if a != b:
            P[b, a] += g - p
            G[b, a] += g
        else:
            P[a, a] += g - p  # mirror cell counts both sides -> exactly 50%
            G[a, a] += g
    return archs, P, G, LP, LG


def spearman(x, y):
    from scipy.stats import rankdata

    rx, ry = rankdata(x), rankdata(y)
    return float(np.corrcoef(rx, ry)[0, 1])


def strengths(archs, W, w):
    """W[a, b] = win rate of a vs b; w: weights over opponents (meta share). -> weighted, unweighted"""
    w = np.asarray(w, float)
    w = w / w.sum()
    return W @ w, W.mean(1)


def seat_stats(res):
    g = res[res >= 0]
    return float((g == 0).mean()), float((g == 2).mean()), int(g.size)


def same_pairs_net(info, res, archs, share):
    """The net pilot's results on exactly this run's list pairs (from games_net.npz) -> archetype cells and strengths."""
    g = load_games("net")
    if g is None:
        return None
    ninfo, nres = g
    nidx = {m["name"]: n for n, m in enumerate(ninfo["lists"])}
    npair = {tuple(p): n for n, p in enumerate(ninfo["pairs"])}
    ai = {a: n for n, a in enumerate(archs)}
    A = len(archs)
    P, G = np.zeros((A, A)), np.zeros((A, A))
    for i, j in info["pairs"]:
        li, lj = info["lists"][i], info["lists"][j]
        a, b = nidx.get(li["name"]), nidx.get(lj["name"])
        if a is None or b is None:
            continue
        if (a, b) in npair:
            p, gg = points(nres[npair[(a, b)]])
        elif (b, a) in npair:
            p, gg = points(nres[npair[(b, a)]])
            p = gg - p
        else:
            continue
        x, y = ai[li["arch"]], ai[lj["arch"]]
        P[x, y] += p
        G[x, y] += gg
        if x != y:
            P[y, x] += gg - p
            G[y, x] += gg
    W = np.where(G > 0, P / np.maximum(G, 1), 0.5)
    sw, su = strengths(archs, W, share)
    return dict(W=W.tolist(), G=G.tolist(), sw=sw.tolist(), su=su.tolist())


def reliability(rows, archs, tlist, rng, reps=500):
    """Noise ceiling of each real metric over these archetypes: Spearman between the metric on a random half of
    the tournaments and on the other half (mean over splits), and the Spearman-Brown full-data estimate 2r/(1+r).
    A bot ranking cannot be expected to correlate with a real metric much above sqrt(full-data reliability)."""
    keys = ["conversion", "conversion16", "pct", "share", "top8_share"]
    rs = {k: [] for k in keys}
    for _ in range(reps):
        perm = list(rng.permutation(tlist))
        h = len(perm) // 2
        ma, mb = real_metrics(rows, perm[:h]), real_metrics(rows, perm[h:])
        for k in keys:
            xa = np.array([ma.get(a, {}).get(k, np.nan) for a in archs], float)
            xb = np.array([mb.get(a, {}).get(k, np.nan) for a in archs], float)
            ok = ~(np.isnan(xa) | np.isnan(xb))
            if ok.sum() > 3:
                rs[k].append(spearman(xa[ok], xb[ok]))
    out = {}
    for k in keys:
        r = float(np.mean(rs[k]))
        out[k] = dict(half=r, full=2 * r / (1 + r) if r > -1 else float("nan"))
    return out


def report(args):
    rows, used, skipped = load_real()
    real = real_metrics(rows)
    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "real_metrics.csv"), "w", newline="", encoding="utf-8") as f:
        wr = csv.writer(f)
        wr.writerow(["archetype", "lists", "share", "top8", "top8_share", "conversion", "conversion16", "mean_pct", "wins",
                     "exp_top8", "p_top8"])
        for a in sorted(real, key=lambda a: -real[a]["n"]):
            r = real[a]
            wr.writerow([a, r["n"], f"{r['share']:.4f}", r["top8"], f"{r['top8_share']:.4f}", f"{r['conversion']:.3f}",
                         f"{r['conversion16']:.3f}", f"{r['pct']:.3f}", r["wins"], f"{r['exp_top8']:.1f}",
                         f"{top8_pvalue(r['top8'], r['exp_top8']):.4f}"])
    out = {"used": used, "skipped": skipped, "n_lists": len(rows)}
    rng = np.random.default_rng(1)
    tlist = sorted({r["tourn"] for r in rows})
    for tag in args.tags:
        g = load_games(tag)
        if g is None:
            continue
        info, res = g
        archs, P, G, LP, LG = arch_matrix(info, res)
        W = np.where(G > 0, P / np.maximum(G, 1), np.nan)
        np.fill_diagonal(W, np.where(np.isnan(np.diag(W)), 0.5, np.diag(W)))  # mirrors not played: 50% by symmetry
        share = np.array([real[a]["share"] for a in archs])
        sw, su = strengths(archs, W, share)
        # matrix csv
        with open(os.path.join(OUT, f"matchups_{tag}.csv"), "w", newline="", encoding="utf-8") as f:
            wr = csv.writer(f)
            wr.writerow(["row_vs_col_winrate"] + archs + ["games_per_cell"])
            for a in range(len(archs)):
                wr.writerow([archs[a]] + [f"{W[a, b]:.3f}" for b in range(len(archs))] + [int(G[a].min())])
        out.setdefault("reliability", reliability(rows, archs, tlist, rng))
        # bootstrap: tournaments resampled (real side), games resampled per list pair (bot side)
        keys = ["conversion", "conversion16", "pct", "share", "top8_share"]
        boot = {k: {"w": [], "u": []} for k in keys}
        lists = info["lists"]
        ai = {a: n for n, a in enumerate(archs)}
        A = len(archs)
        pair_p, pair_g, pair_ab = [], [], []
        for pi, (i, j) in enumerate(info["pairs"]):
            p, gg = points(res[pi])
            pair_p.append(p)
            pair_g.append(gg)
            pair_ab.append((ai[lists[i]["arch"]], ai[lists[j]["arch"]]))
        pair_p, pair_g = np.array(pair_p), np.array(pair_g)
        pa = np.array([x[0] for x in pair_ab])
        pb = np.array([x[1] for x in pair_ab])
        boot_rank_bot = []
        for _ in range(args.boot):
            ts = list(rng.choice(tlist, len(tlist)))
            rb = real_metrics(rows, ts)
            q = np.where(pair_g > 0, pair_p / np.maximum(pair_g, 1), 0.5)
            pb_ = rng.binomial(pair_g, np.clip(q, 0, 1)).astype(float)
            Pb = np.zeros((A, A))
            Gb = np.zeros((A, A))
            np.add.at(Pb, (pa, pb), pb_)
            np.add.at(Gb, (pa, pb), pair_g)
            off = pa != pb
            np.add.at(Pb, (pb[off], pa[off]), pair_g[off] - pb_[off])
            np.add.at(Gb, (pb[off], pa[off]), pair_g[off])
            mir = ~off
            np.add.at(Pb, (pa[mir], pa[mir]), pair_g[mir] - pb_[mir])
            np.add.at(Gb, (pa[mir], pa[mir]), pair_g[mir])
            Wb = np.where(Gb > 0, Pb / np.maximum(Gb, 1), 0.5)
            shb = np.array([rb.get(a, {"share": 1e-6})["share"] for a in archs])
            swb, sub = strengths(archs, Wb, shb)
            boot_rank_bot.append(np.argsort(np.argsort(-swb)))
            for k in keys:
                x = np.array([rb[a][k] if a in rb else np.nan for a in archs])
                if k == "pct":
                    x = -x
                ok = ~np.isnan(x)
                if ok.sum() > 3:
                    boot[k]["w"].append(spearman(swb[ok], x[ok]))
                    boot[k]["u"].append(spearman(sub[ok], x[ok]))
        corr = {}
        for k in keys:
            x = np.array([real[a][k] for a in archs])
            if k == "pct":
                x = -x
            corr[k] = dict(w=spearman(sw, x), u=spearman(su, x),
                           w_ci=list(np.percentile(boot[k]["w"], [2.5, 97.5])) if boot[k]["w"] else None,
                           u_ci=list(np.percentile(boot[k]["u"], [2.5, 97.5])) if boot[k]["u"] else None)
        s0, dr, ng = seat_stats(res)
        # mirror sanity: same-list self pairs (seat-0 rate) and same-archetype different lists
        self_pairs = [pi for pi, (i, j) in enumerate(info["pairs"]) if i == j]
        s0_self, _, n_self = seat_stats(res[self_pairs]) if self_pairs else (np.nan, 0, 0)
        mir = []
        for pi, (i, j) in enumerate(info["pairs"]):
            if i != j and lists[i]["arch"] == lists[j]["arch"]:
                p, gg = points(res[pi])
                mir.append((lists[i]["name"], lists[j]["name"], p / max(gg, 1), gg))
        lw = np.where(LG > 0, LP / np.maximum(LG, 1), np.nan)
        list_strength = [(lists[i]["name"], float(np.nansum(lw[i] * share[[ai[m["arch"]] for m in lists]] /
                                                           np.array([sum(1 for m2 in lists if m2["arch"] == m["arch"]) for m in lists])) /
                                                   share.sum()), int(LG[i].sum())) for i in range(len(lists))]
        vs_net = same_pairs_net(info, res, archs, share) if tag != "net" else None
        out[tag] = dict(vs_net=vs_net, info={k: v for k, v in info.items() if k != "pairs"}, archs=archs, W=W.tolist(), G=G.tolist(),
                        sw=sw.tolist(), su=su.tolist(), corr=corr, seat0=s0, draws=dr, games=ng, seat0_self=s0_self,
                        n_self=n_self, mirrors=mir, list_strength=list_strength,
                        bot_rank_ci=np.percentile(np.array(boot_rank_bot), [2.5, 97.5], axis=0).tolist() if boot_rank_bot else None)
    json.dump(out, open(os.path.join(OUT, "analysis.json"), "w", encoding="utf-8"), indent=1, default=float)
    print_summary(out, real)


def print_summary(out, real):
    print(f"real: {out['n_lists']} lists from {len(out['used'])} tournaments (skipped {len(out['skipped'])})")
    if "reliability" in out:
        print("real-metric split-half reliability (Spearman, half / Spearman-Brown full):",
              {k: (round(v["half"], 2), round(v["full"], 2)) for k, v in out["reliability"].items()})
    for tag in [k for k in out if k not in ("used", "skipped", "n_lists", "reliability")]:
        o = out[tag]
        print(f"\n== {tag}: update {o['info']['update']}, {o['games']} games, seat0 {o['seat0']:.3f}, draws {o['draws']:.3f}, "
              f"self-mirror seat0 {o['seat0_self']:.3f} ({o['n_self']})")
        order = np.argsort(-np.array(o["sw"]))
        print(f"{'archetype':28s} {'botW':>6s} {'botU':>6s} {'share':>6s} {'conv':>5s} {'cv16':>5s} {'pct':>5s} {'wins':>4s}")
        for i in order:
            a = o["archs"][i]
            r = real[a]
            print(f"{a:28s} {o['sw'][i]:6.3f} {o['su'][i]:6.3f} {r['share']:6.3f} {r['conversion']:5.2f} {r['conversion16']:5.2f} {r['pct']:5.3f} {r['wins']:4d}")
        for k, c in o["corr"].items():
            print(f"spearman vs {k:10s}: weighted {c['w']:+.2f} {np.round(c['w_ci'], 2) if c['w_ci'] else ''}  "
                  f"unweighted {c['u']:+.2f} {np.round(c['u_ci'], 2) if c['u_ci'] else ''}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("phase", choices=["real", "play", "report", "select"])
    ap.add_argument("--ckpt", default=os.path.join(ROOT, "py", "python", "train", "runs", "vast_4090", "latest.pt"))
    ap.add_argument("--pilot", default="net")
    ap.add_argument("--tag", default="net")
    ap.add_argument("--tags", nargs="*", default=["net", "search"])
    ap.add_argument("--top", type=int, default=16)
    ap.add_argument("--lists", type=int, default=3)
    ap.add_argument("--min-lists", type=int, default=10)
    ap.add_argument("--units", type=int, default=32)
    ap.add_argument("--minutes", type=float, default=0)
    ap.add_argument("--cross-only", action="store_true", help="skip same-archetype pairs (mirrors are 50%% when pooled)")
    ap.add_argument("--envs", type=int, default=384)
    ap.add_argument("--threads", type=int, default=0)
    ap.add_argument("--max-batch", type=int, default=384)
    ap.add_argument("--seed", type=int, default=20261109)
    ap.add_argument("--boot", type=int, default=2000)
    ap.add_argument("--log-every", type=float, default=60)
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    if args.phase == "real":
        rows, used, skipped = load_real()
        m = real_metrics(rows)
        print(f"{len(rows)} lists, {len(used)} tournaments used, skipped (other format): {skipped}")
        for a in sorted(m, key=lambda a: -m[a]["n"])[:30]:
            r = m[a]
            print(f"{a:28s} n={r['n']:4d} share={r['share']:.3f} top8={r['top8']:3d} conv={r['conversion']:.2f} pct={r['pct']:.3f} wins={r['wins']}")
    elif args.phase == "select":
        sys.path.insert(0, os.path.join(ROOT, "py", "python", "train"))
        import envutil  # noqa: F401
        from envutil import ptcg_py

        rows, _, _ = load_real()
        dt = ptcg_py.DeckTools(os.path.join(ROOT, "data", "real_cards.json"))
        for a, picked in select(rows, args.top, args.lists, args.min_lists, dt):
            print(a, [p["name"] for p in picked])
    elif args.phase == "play":
        sys.path.insert(0, os.path.join(ROOT, "py", "python", "train"))
        play(args)
    else:
        report(args)


if __name__ == "__main__":
    main()
