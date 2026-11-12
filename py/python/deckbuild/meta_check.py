"""Meta check: does the trained pilot's judgement of decks match real tournament results?

    python -I py/python/deckbuild/meta_check.py real                       # real metrics only (no GPU)
    python -I py/python/deckbuild/meta_check.py play --ckpt X.pt --units 32  # net round-robin (resumable)
    python -I py/python/deckbuild/meta_check.py play --ckpt X.pt --pilot "search:CKPT,mode=is,sims=16,leaves=4,batch=256" \
        --tag search --top 5 --lists 1 --units 4
    python -I py/python/deckbuild/meta_check.py report                      # analysis + report tables
    python -I py/python/deckbuild/meta_check.py verdict                     # report.md + PASS/FAIL vs the pass bar

    --procs N      worker processes for `play` (default: cores/3 with a search pilot, else 1): units are handed out
                   one at a time to N processes with --envs/N envs each (ISMCTS is a Python tree loop, one process
                   drives ~3 cores). A unit's games depend on the envs per process, not on N or on unit order.
    --out DIR      write everything to DIR instead of decks/meta_check/ (e.g. decks/meta_check/<tag>/)
    --jp PATTERN   also play the most-played Japanese City League archetypes whose name matches the fnmatch PATTERN
                   (e.g. "Mega_Kangaskhan*", from decks/limitless_jp -> decks/real/jp*), --jp-top of them with
                   >= --jp-min-lists lists. They have no comparable real metric (only a few lists per event are
                   published): they count in the matchup matrix and the strengths (weighted with the median share of
                   the field) but not in the Spearman correlations.
    --include A..  force these archetypes into the field even if they are not in the --top most played.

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
def load_real_jp(pattern):
    """Japanese City League lists (decks/limitless_jp/<t>/NN_<Arch>.json -> decks/real/jp<t>/) whose archetype matches
    the fnmatch pattern; same row format as load_real (placing metrics are not comparable: few lists per event)."""
    import fnmatch

    rows = []
    for t in sorted(glob.glob(os.path.join(ROOT, "decks", "limitless_jp", "*", ""))):
        tid = "jp" + os.path.basename(os.path.dirname(t))
        fs = sorted(glob.glob(os.path.join(t, "[0-9]*.json")))
        recs = []
        for f in fs:
            arch = re.match(r"\d+_(.*)\.json", os.path.basename(f)).group(1)
            if not fnmatch.fnmatchcase(arch, pattern):
                continue
            c = os.path.join(ROOT, "decks", "real", tid, os.path.basename(f)[:-5] + ".txt")
            pl = int(json.load(open(f, encoding="utf-8"))["placing"])
            recs.append((pl, arch, f, c if os.path.exists(c) else None))
        for r, (pl, arch, f, c) in enumerate(sorted(recs)):
            rows.append(dict(tourn=tid, placing=pl, rank=r + 1, n=len(fs), arch=arch, json=f, txt=c))
    return rows


def load_real(min_conv=0.5):
    """-> (rows, tournaments_used, tournaments_skipped). row: tourn, placing, rank, n, archetype, json, txt|None"""
    rows, used, skipped = [], [], []
    for t in sorted(glob.glob(os.path.join(ROOT, "decks", "limitless", "*", ""))):
        tid = os.path.basename(os.path.dirname(t))
        if tid.startswith("online-"):
            # per-archetype samples from online events (tools/fetch_online_lists.py), not a top cut: their field
            # shares / win rates come from decks/limitless_online/meta.json instead
            continue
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
def _tourn_num(t):
    """Numeric tournament id for tie-breaks ("jp5183" -> 5183); non-numeric ids (e.g. "online-...") -> 0."""
    s = t.lstrip("jp")
    return int(s) if s.isdigit() else 0


def select(rows, top, lists, min_lists, dt):
    """Most-played archetypes (>= min_lists lists) and `lists` representative lists each: best placing percentile
    first (ties: newer tournament), distinct card multisets, at most one per tournament where possible."""
    m = real_metrics(rows)
    archs = [a for a in sorted(m, key=lambda a: (-m[a]["n"], a)) if m[a]["n"] >= min_lists]
    sel = []
    for a in archs:
        cand = [r for r in rows if r["arch"] == a and r["txt"]]
        cand.sort(key=lambda r: ((r["rank"] - 0.5) / r["n"], -_tourn_num(r["tourn"])))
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

    import procpool
    from arena import Arena
    from envutil import ptcg_py

    rows, _, _ = load_real()
    pool = os.path.join(ROOT, "data", "real_cards.json")
    dt = ptcg_py.DeckTools(pool)
    sel = select(rows, args.top, args.lists, args.min_lists, dt)
    have = {a for a, _ in sel}
    if args.include:
        sel += [x for x in select(rows, 10**6, args.lists, 1, dt) if x[0] in args.include and x[0] not in have]
        have = {a for a, _ in sel}
    if args.jp:
        jsel = [x for x in select(load_real_jp(args.jp), 10**6, args.lists, args.jp_min_lists, dt) if x[0] not in have]
        sel += jsel[:args.jp_top]
        print("JP archetypes added:", [a for a, _ in jsel[:args.jp_top]] or "none (raise --jp-top / lower --jp-min-lists)")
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
    any_deck = meta[0]["path"] if os.path.isabs(meta[0]["path"]) else os.path.join(ROOT, meta[0]["path"])
    procs = args.procs if args.procs > 0 else (procpool.default_procs() if args.pilot.startswith("search") else 1)
    todo_units = [k for k in range(args.units) if (res[:, k] < 0).any()]
    procs = max(1, min(procs, len(todo_units)))
    if procs > 1:
        n_envs, threads = procpool.share(procs, args.envs, args.threads)
        upd = torch.load(args.ckpt, map_location="cpu", weights_only=False).get("update")
    else:
        arena = Arena(pool, args.ckpt, any_deck, n_envs=args.envs, threads=args.threads, seed=args.seed, max_batch=args.max_batch)
        upd = arena.ckpt_update
    json.dump(dict(ckpt=args.ckpt, update=upd, pilot=args.pilot, units=args.units, seed=args.seed,
                   lists=meta, pairs=pairs), open(info_path, "w", encoding="utf-8"), indent=1)
    print(f"{len(sel)} archetypes, {L} lists, {len(pairs)} list pairs, {args.units} units -> "
          f"{len(pairs) * args.units * 2} games; ckpt update {upd}; pilot {args.pilot}"
          + (f"; {procs} worker processes x {n_envs} envs x {threads} threads" if procs > 1 else ""), flush=True)

    def unit_job(k):
        """unit k: every unfinished list pair, both seats, on the unit's deal seed; the net's sampling generator is
        reseeded per unit, so a unit's games do not depend on the units played before it (or on the process)."""
        todo = [pi for pi in range(len(pairs)) if (res[pi, k] < 0).any()]
        s = mix(args.seed, 0x3E7A, k)  # the same deal seed for every list pair in unit k
        matches = []
        for pi in todo:
            i, j = pairs[pi]
            matches.append((i, j, s))
            matches.append((j, i, s))
        return todo, dict(id=k, ckpt=args.ckpt, decks=decks, matches=matches, pilot=args.pilot,
                          gen_seed=mix(args.seed, 0x6E7, k), label=f"unit {k}", log_every=args.log_every)

    def store(k, todo, w, dt_, n_done):
        for n_, pi in enumerate(todo):
            res[pi, k, 0] = w[2 * n_]
            res[pi, k, 1] = w[2 * n_ + 1]
        np.savez_compressed(res_path, res=res)
        print(f"unit {k + 1}/{args.units} ({n_done}/{len(todo_units)} this run): {2 * len(todo)} games in {dt_:.0f}s "
              f"({2 * len(todo) / max(dt_, 1e-9):.1f} games/s), total {time.perf_counter() - t_start:.0f}s "
              f"({games_run[0] / max(time.perf_counter() - t_start, 1e-9):.2f} games/s overall)", flush=True)

    t_start = time.perf_counter()
    games_run = [0]
    over = lambda: args.minutes and time.perf_counter() - t_start > args.minutes * 60  # noqa: E731
    if procs == 1:
        for n_done, k in enumerate(todo_units, 1):
            todo, job = unit_job(k)
            arena._gen.manual_seed(job["gen_seed"] & ((1 << 63) - 1))
            t0 = time.perf_counter()
            w = arena.run(decks, job["matches"], pilot=args.pilot, log_every=args.log_every, label=job["label"])
            games_run[0] += len(w)
            store(k, todo, w, time.perf_counter() - t0, n_done)
            if over():
                print(f"time budget reached after unit {k + 1}", flush=True)
                break
        del arena
    else:
        # units are handed out one at a time (the next free worker takes the next unit); results are written
        # in completion order, each unit to its own slot, exactly as the single-process loop would
        ap = procpool.ArenaPool(procs, pool, any_deck, n_envs=n_envs, threads=threads, max_batch=args.max_batch, seed=args.seed)
        pending, running, n_done = list(todo_units), {}, 0
        try:
            while pending or running:
                while pending and len(running) < procs and not over():
                    k = pending.pop(0)
                    todo, job = unit_job(k)
                    running[k] = (todo, ap.submit(job), time.perf_counter())
                if not running:
                    print(f"time budget reached: {len(pending)} units not started", flush=True)
                    break
                for k in [k for k, (_, r, _) in running.items() if r.ready()]:
                    todo, r, t0 = running.pop(k)
                    _, w, _, _ = r.get()
                    games_run[0] += len(w)
                    n_done += 1
                    store(k, todo, w, time.perf_counter() - t0, n_done)
                time.sleep(0.2)
        finally:
            ap.close()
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
        fill = float(np.median([real[a]["share"] for a in archs if a in real])) if any(a in real for a in archs) else 1.0
        share = np.array([real[a]["share"] if a in real else fill for a in archs])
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
            shb = np.array([rb[a]["share"] if a in rb else (fill if a not in real else 1e-6) for a in archs])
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
            x = np.array([real[a][k] if a in real else np.nan for a in archs])
            if k == "pct":
                x = -x
            ok = ~np.isnan(x)
            corr[k] = dict(w=spearman(sw[ok], x[ok]), u=spearman(su[ok], x[ok]),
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
        out[tag] = dict(no_real=[a for a in archs if a not in real], vs_net=vs_net, info={k: v for k, v in info.items() if k != "pairs"}, archs=archs, W=W.tolist(), G=G.tolist(),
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
            r = real.get(a, dict(share=0.0, conversion=0.0, conversion16=0.0, pct=0.0, wins=0))
            print(f"{a:28s} {o['sw'][i]:6.3f} {o['su'][i]:6.3f} {r['share']:6.3f} {r['conversion']:5.2f} {r['conversion16']:5.2f} {r['pct']:5.3f} {r['wins']:4d}")
        for k, c in o["corr"].items():
            print(f"spearman vs {k:10s}: weighted {c['w']:+.2f} {np.round(c['w_ci'], 2) if c['w_ci'] else ''}  "
                  f"unweighted {c['u']:+.2f} {np.round(c['u_ci'], 2) if c['u_ci'] else ''}")


# ------------------------------------------------------------------------------------------- verdict
PASS_BAR = dict(max_search_gap=0.15, max_extreme_frac=0.15, extreme=(0.25, 0.75), min_rho=0.6, min_rho_lo=0.3,
                min_rho_online=0.5, max_real_gap=0.15)


def verdict(args):
    """report.md + verdict.json in OUT from analysis.json, against the pass bar of decks/meta_check/report.md section 5:
    (1) no archetype more than 15 pp from its search-pilot strength (on the search run's own list pairs),
    (2) fewer than 15% of the archetype cells outside 25-75%,
    (3) rho (meta-weighted net strength vs real top-8 share) >= 0.6 with the 95% CI excluding 0.3 -- or, when
        decks/limitless_online/meta.json covers >= 6 field archetypes, instead: rho (net strength weighted by the real
        online entry shares vs the real match win rate) >= 0.5 and no archetype more than 15 pp from its real match WR.
    Also lists the archetypes the net likely misjudges (search gap > 15 pp, strength outside 25-75%, or --known ones
    that search did not re-check) for the deck builder to exclude when the check fails."""
    p = os.path.join(OUT, "analysis.json")
    if not os.path.exists(p):
        raise SystemExit(f"no {p}: run the report phase first")
    an = json.load(open(p, encoding="utf-8"))
    rows, _, _ = load_real()
    real = real_metrics(rows)
    net = an.get("net")
    if net is None:
        raise SystemExit("analysis.json has no net results")
    b = PASS_BAR
    archs = net["archs"]
    A = len(archs)
    W = np.array(net["W"], float)
    crit = []
    srch = an.get("search")
    gap = {}
    if srch and srch.get("vs_net"):
        for a, s_, n_ in zip(srch["archs"], srch["sw"], srch["vs_net"]["sw"]):
            if a in archs:  # the net run must hold this archetype's lists, else vs_net has no games for it
                gap[a] = s_ - n_
    if gap:
        worst = max(gap, key=lambda a: abs(gap[a]))
        mg = abs(gap[worst])
        crit.append(("no archetype > 15 pp from its search-pilot strength", mg <= b["max_search_gap"],
                     f"max |search - net| = {100 * mg:.1f} pp ({worst}) over {len(gap)} archetypes"))
    else:
        crit.append(("no archetype > 15 pp from its search-pilot strength", False, "not checked (no search run)"))
    iu = np.triu_indices(A, 1)
    cells = W[iu]
    cells = cells[~np.isnan(cells)]
    lo, hi = b["extreme"]
    fr = float(((cells < lo) | (cells > hi)).mean()) if cells.size else 1.0
    crit.append(("< 15% of archetype cells outside 25-75%", fr < b["max_extreme_frac"],
                 f"{100 * fr:.1f}% of {cells.size} cells outside {int(100 * lo)}-{int(100 * hi)}%"))
    c = net["corr"]["top8_share"]
    ci = c.get("w_ci") or [float("nan"), float("nan")]
    ok3 = bool(c["w"] >= b["min_rho"] and ci[0] > b["min_rho_lo"])
    top8 = ("rho vs top-8 share >= 0.6, CI excluding 0.3", ok3, f"rho {c['w']:+.2f} [{ci[0]:+.2f}, {ci[1]:+.2f}]")
    # Limitless online full fields (tools/fetch_limitless_online.py): real match win rate per archetype. When it covers
    # >= 6 field archetypes it replaces the top-8 criterion (top-cut metrics carry little signal, report.md section 1):
    # the net's strength against the field weighted by real ENTRY shares vs the real match win rate.
    onl, on = None, {}
    op = args.online if os.path.isabs(args.online) else os.path.join(ROOT, args.online)
    if os.path.exists(op):
        onl = json.load(open(op, encoding="utf-8"))
        on = {a: g for a, g in onl.get("archetypes", {}).items() if g.get("matches", 0) >= args.online_min_matches}
    common = [a for a in archs if a in on]
    online = None
    if len(common) >= 6:
        Wf = np.where(np.isnan(W), 0.5, W)
        fill = min(g["share"] for g in on.values())
        w = np.array([onl["archetypes"][a]["share"] if a in onl["archetypes"] else fill for a in archs])
        s_on = Wf @ (w / w.sum())
        idx = [archs.index(a) for a in common]
        bot = s_on[idx]
        wr = np.array([on[a]["wr"] for a in common])
        se = np.array([on[a]["wr_se"] for a in common])
        rho = spearman(bot, wr)
        rng = np.random.default_rng(7)
        bs = [spearman(bot, wr + rng.standard_normal(len(wr)) * se) for _ in range(1000)]
        rci = [float(x) for x in np.percentile(bs, [2.5, 97.5])]
        gaps = {a: float(s_on[archs.index(a)] - on[a]["wr"]) for a in common}
        worst = max(gaps, key=lambda a: abs(gaps[a]))
        online = dict(rho=rho, ci=rci, gaps=gaps, n=len(common), source=f"{onl.get('since')}..{onl.get('until')}",
                      players=onl.get("players"), strength=dict(zip(archs, s_on.tolist())))
        crit.append((f"rho vs real match WR (Limitless online) >= {b['min_rho_online']}", bool(rho >= b["min_rho_online"]),
                     f"rho {rho:+.2f} [{rci[0]:+.2f}, {rci[1]:+.2f}] over {len(common)} archetypes"))
        crit.append(("no archetype > 15 pp from its real match WR", abs(gaps[worst]) <= b["max_real_gap"],
                     f"max |bot - real| = {100 * abs(gaps[worst]):.1f} pp ({worst})"))
    else:
        crit.append(top8)
    passed = all(x[1] for x in crit)
    sw = dict(zip(archs, net["sw"]))
    flagged = {}
    for a, g in gap.items():
        if abs(g) > b["max_search_gap"]:
            flagged[a] = f"search {100 * g:+.0f} pp vs net"
    for a, v in sw.items():
        if v > hi or v < lo:
            flagged.setdefault(a, f"net strength {100 * v:.0f}% vs the field")
    for a, g in (online or {}).get("gaps", {}).items():
        if abs(g) > b["max_real_gap"]:
            flagged.setdefault(a, f"bot {100 * online['strength'][a]:.0f}% vs real match WR {100 * on[a]['wr']:.0f}%")
    for a in args.known:
        if a in sw and a not in gap and a not in flagged:
            flagged[a] = "misjudged in the previous check, not re-checked by search"
    line = (f"META_CHECK {'PASS' if passed else 'FAIL'}: " + "; ".join(f"{'ok' if x[1] else 'FAIL'} {x[2]}" for x in crit)
            + f"; spearman(top8_share) {c['w']:+.2f}")
    v = dict(passed=passed, line=line, criteria=[dict(name=n, ok=o, value=t) for n, o, t in crit], spearman_top8=c["w"],
             spearman_top8_ci=ci, spearman_share=net["corr"]["share"]["w"], flagged=flagged, update=net["info"]["update"],
             ckpt=net["info"]["ckpt"], no_real=net.get("no_real", []), search_gap=gap,
             strengths={a: sw[a] for a in archs}, online=online, top8_criterion=dict(name=top8[0], ok=top8[1], value=top8[2]),
             spearman_online=online["rho"] if online else None)
    json.dump(v, open(os.path.join(OUT, "verdict.json"), "w", encoding="utf-8"), indent=1, default=float)
    ci_r = net.get("bot_rank_ci")
    order = np.argsort(-np.array(net["sw"]))
    L = [f"# Meta check: {os.path.basename(OUT)}", "",
         f"- checkpoint `{net['info']['ckpt']}`, update {net['info']['update']}, pilot `{net['info']['pilot']}`",
         f"- {net['games']:,} net games, {len(net['info']['lists'])} lists, {A} archetypes; seat 0 wins {100 * net['seat0']:.1f}%, "
         f"self-mirror seat 0 {100 * net['seat0_self']:.1f}%, draws {100 * net['draws']:.2f}%",
         (f"- search run: {srch['games']:,} games over {len(srch['archs'])} archetypes (`{srch['info']['pilot']}`)" if srch
          else "- search run: none"),
         f"- real side: {an['n_lists']} published lists from {len(an['used'])} tournaments; JP archetypes without a comparable "
         f"real metric (left out of the correlations): {', '.join(net.get('no_real', [])) or 'none'}",
         "", "## Verdict", "", f"**{'PASS' if passed else 'FAIL'}** against the pass bar of `decks/meta_check/report.md` section 5.", "",
         "| criterion | result | value |", "|---|---|---|"]
    L += [f"| {n} | {'ok' if o else '**FAIL**'} | {t} |" for n, o, t in crit]
    L += ["", "Flagged (likely misjudged by the net pilot; the deck builder leaves them out of its seeds and meta field when "
          "the check fails):", ""]
    L += [f"- {a}: {why}" for a, why in flagged.items()] or ["- none"]
    L += ["", "## Strength vs the field (net pilot)", "",
          "| # | archetype | win% meta-wtd | win% unwtd | rank 95% CI | search win% (gap) | share | top-8 share | conversion |",
          "|---|---|---|---|---|---|---|---|---|"]
    for rk, i in enumerate(order):
        a = archs[i]
        r = real.get(a)
        sg = f"{100 * (srch['sw'][srch['archs'].index(a)]):.1f} ({100 * gap[a]:+.1f})" if a in gap else ""
        rci = f"{int(ci_r[0][i]) + 1}-{int(ci_r[1][i]) + 1}" if ci_r else ""
        L.append(f"| {rk + 1} | {a}{' (JP)' if r is None else ''} | {100 * net['sw'][i]:.1f} | {100 * net['su'][i]:.1f} | {rci} | {sg} | "
                 + (f"{100 * r['share']:.1f}% | {100 * r['top8_share']:.1f}% | {r['conversion']:.2f} |" if r else "- | - | - |"))
    if online:
        L += ["", f"## Bot strength vs real match win rate (Limitless online {online['source']}, {online['players']} players)", "",
              "Bot strength here is weighted by the real online entry shares. The real WR includes mirrors, so popular decks "
              "are pulled toward 50%.", "", "| archetype | bot win% (online-wtd) | real match WR | 95% | gap | entry share |", "|---|---|---|---|---|---|"]
        for a in sorted(online["gaps"], key=lambda a: -on[a]["wr"]):
            g = on[a]
            L.append(f"| {a} | {100 * online['strength'][a]:.1f} | {100 * g['wr']:.1f} | ±{196 * g['wr_se']:.1f} | "
                     f"{100 * online['gaps'][a]:+.1f} | {100 * g['share']:.1f}% |")
        L += ["", f"Top-8 criterion (informational now): {'ok' if top8[1] else 'FAIL'} {top8[2]}"]
    L += ["", "## Rank agreement (Spearman, meta-weighted net strength vs real metric, 95% bootstrap CI)", "",
          "| metric | rho | 95% CI | reliability (full) |", "|---|---|---|---|"]
    rel = an.get("reliability", {})
    for k, cc in net["corr"].items():
        ci_ = cc.get("w_ci")
        L.append(f"| {k} | {cc['w']:+.2f} | {'[%+.2f, %+.2f]' % tuple(ci_) if ci_ else ''} | "
                 f"{rel.get(k, {}).get('full', float('nan')):+.2f} |")
    L += ["", "Matchup matrix: `matchups_net.csv`; all numbers: `analysis.json`, `verdict.json`.", "", line, ""]
    with open(os.path.join(OUT, "report.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(L))
    print(line)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("phase", choices=["real", "play", "report", "select", "verdict"])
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
    ap.add_argument("--threads", type=int, default=0, help="Rust threads (0: all cores; with --procs > 1 split per worker)")
    ap.add_argument("--procs", type=int, default=0,
                    help="worker processes, units handed out one at a time, each with --envs/procs envs and its own search "
                         "trees (0: cores/3 for a search pilot, 1 for net). A unit's games depend on the envs per process, "
                         "not on the number of processes: --procs 4 --envs 256 plays the games of --procs 1 --envs 64")
    ap.add_argument("--max-batch", type=int, default=384)
    ap.add_argument("--seed", type=int, default=20261109)
    ap.add_argument("--boot", type=int, default=2000)
    ap.add_argument("--log-every", type=float, default=60)
    ap.add_argument("--out", default=None, help="output folder (default decks/meta_check)")
    ap.add_argument("--jp", default="", help="fnmatch pattern of JP archetypes to add, e.g. 'Mega_Kangaskhan*'")
    ap.add_argument("--jp-top", type=int, default=4)
    ap.add_argument("--jp-min-lists", type=int, default=8)
    ap.add_argument("--include", nargs="*", default=[], help="archetypes forced into the field")
    ap.add_argument("--online", default="decks/limitless_online/meta.json",
                    help="Limitless online fields (tools/fetch_limitless_online.py); the verdict uses its real match WR when present")
    ap.add_argument("--online-min-matches", type=int, default=60)
    ap.add_argument("--known", nargs="*", default=["Crustle", "Slowking", "Rocket_s_Honchkrow"],
                    help="archetypes the previous check found misjudged (flagged when search could not check them)")
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    global OUT
    if args.out:
        OUT = os.path.abspath(args.out)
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
        if args.jp:
            for a, picked in select(load_real_jp(args.jp), args.jp_top, args.lists, args.jp_min_lists, dt):
                print("JP", a, [p["name"] for p in picked])
    elif args.phase == "play":
        sys.path.insert(0, os.path.join(ROOT, "py", "python", "train"))
        play(args)
    elif args.phase == "verdict":
        verdict(args)
    else:
        report(args)


if __name__ == "__main__":
    main()
