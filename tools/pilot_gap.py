"""Pilot gap: where does the net pilot lose the most, measured two ways, and which decks should search distillation
(py/python/search/distill_worker.py --decks) spend its games on?

    python -I tools/pilot_gap.py                                   # newest decks/meta_check/<tag>/ (else decks/meta_check)
    python -I tools/pilot_gap.py --mc decks/meta_check/vast_next_u4210 --out decks/pilot_gap.json

Inputs: a meta_check.py output dir (games_net.npz + lists_net.json: the net round robin; games_search.npz +
lists_search.json: the ISMCTS pilot on a subset of the same list pairs) and decks/limitless_online/meta.json (real
online fields: entry shares + match win rates, tools/fetch_limitless_online.py).

Per archetype a (both as fractions, reported in points):
  search_gain  = WR_search(a) - WR_net(a) on exactly the search run's list pairs (the net's results on the same
                 pairings come from games_net.npz), each opponent archetype b weighted by its real online entry share
                 (archetypes missing from the online data: the smallest online share), mirrors left out.
                 > 0: a search pilot wins more with the deck than the net does -> the net misplays it.
  reality_gap  = real match WR (online) - bot WR, where bot WR is the net's strength vs the field weighted by the real
                 online entry shares (exactly meta_check.py verdict's `online.strength`: unplayed cells 0.5, mirrors 0.5).
                 > 0: humans win more with the deck than the net -> underrated / misplayed by the net.
Intervals (95%): bootstrap over the paired seeds ("units") of every list pair (net and search resampled
independently), plus N(0, wr_se) noise on the real WR (binomial standard error of its match record).

Flagged for distillation (`decks`):  search_gain lower bound >= 0 and point >= --min-gain (8 pts), or reality_gap
point >= --min-real (10 pts) with lower bound > 0. Overrated decks (reality_gap <= -min-real, upper bound < 0) are NOT
distillation targets (search would only teach the net to play them even better): they are listed as
`exploiter_targets` (the net's opponents misplay against them, or the net overrates them).
Weights of the flagged decks are proportional to their gap (the larger of the flagged gains), clipped to
[--floor, --cap] and renormalised. pattern = "[0-9][0-9]_<Archetype>.txt" (exact archetype, the same patterns as
tools/meta_weights.py, matched by envutil.match_decks against the decks/real basenames).

Writes --out (JSON, default <mc>/pilot_gap.json) and the same name with .md (markdown table); prints the table.
"""
import argparse
import glob
import json
import os
import site
import sys

if site.getusersitepackages() not in sys.path:  # python -I safe (same as meta_check.py)
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))


def rel(p):
    return p if os.path.isabs(p) else os.path.join(ROOT, p)


def newest_mc():
    """Newest meta_check output dir with a net round robin (by games_net.npz mtime); decks/meta_check itself counts."""
    cands = [os.path.dirname(p) for p in glob.glob(os.path.join(ROOT, "decks", "meta_check", "**", "games_net.npz"), recursive=True)]
    if not cands:
        return None
    return max(cands, key=lambda d: os.path.getmtime(os.path.join(d, "games_net.npz")))


def load_tag(d, tag):
    p = os.path.join(d, f"games_{tag}.npz")
    if not os.path.exists(p):
        return None
    info = json.load(open(os.path.join(d, f"lists_{tag}.json"), encoding="utf-8"))
    res = np.load(p)["res"]
    return info, res


def unit_points(res):
    """res (pairs, units, 2) winner seats (-1 = not played, 2 = draw) -> points of the pair's first list and games,
    per unit (pairs, units). The first list sits in seat 0 in game 0 and in seat 1 in game 1 (meta_check.points)."""
    g0, g1 = res[..., 0].astype(np.int64), res[..., 1].astype(np.int64)
    p = (np.where(g0 == 2, 0.5, (g0 == 0).astype(float)) * (g0 >= 0)
         + np.where(g1 == 2, 0.5, (g1 == 1).astype(float)) * (g1 >= 0))
    g = (g0 >= 0).astype(float) + (g1 >= 0).astype(float)
    return p, g


def incidence(pair_ab, A):
    """M1[p, a*A+b] = 1 (the pair's first-list points go to cell a,b), M2[p, b*A+a] = 1 (the rest to b,a); a mirror pair
    (a == b) hits the same cell twice, so its cell is exactly 50% (meta_check.arch_matrix)."""
    n = len(pair_ab)
    M1 = np.zeros((n, A * A))
    M2 = np.zeros((n, A * A))
    for k, (a, b) in enumerate(pair_ab):
        M1[k, a * A + b] = 1
        M2[k, b * A + a] = 1
    return M1, M2


def cells(Pp, Gp, M1, M2, A):
    """pair points / games (..., pairs) -> archetype cell points / games (..., A, A)."""
    P = Pp @ M1 + (Gp - Pp) @ M2
    G = Gp @ (M1 + M2)
    sh = Pp.shape[:-1] + (A, A)
    return P.reshape(sh), G.reshape(sh)


def boot_pairs(p, g, B, rng, chunk=64):
    """Bootstrap over units within every pair -> (B, pairs) points and games (B x resampled sums)."""
    n, U = p.shape
    outP = np.empty((B, n))
    outG = np.empty((B, n))
    rows = np.arange(n)[None, :, None]
    for s in range(0, B, chunk):
        k = min(chunk, B - s)
        idx = rng.integers(0, U, (k, n, U))
        outP[s:s + k] = p[rows, idx].sum(-1)
        outG[s:s + k] = g[rows, idx].sum(-1)
    return outP, outG


def ci(x):
    x = np.asarray(x, float)
    x = x[~np.isnan(x)]
    if not x.size:
        return [None, None]
    lo, hi = np.percentile(x, [2.5, 97.5])
    return [float(lo), float(hi)]


def analyse(mc, online_path, min_matches, B, seed):
    rng = np.random.default_rng(seed)
    net = load_tag(mc, "net")
    if net is None:
        raise SystemExit(f"no games_net.npz in {mc}")
    ninfo, nres = net
    lists = ninfo["lists"]
    archs = list(dict.fromkeys(m["arch"] for m in lists))
    ai = {a: k for k, a in enumerate(archs)}
    A = len(archs)
    npair_ab = [(ai[lists[i]["arch"]], ai[lists[j]["arch"]]) for i, j in ninfo["pairs"]]
    M1, M2 = incidence(npair_ab, A)
    np_u, ng_u = unit_points(nres)

    onl, on = {}, {}
    if online_path and os.path.exists(online_path):
        onl = json.load(open(online_path, encoding="utf-8"))
        on = {a: g for a, g in onl.get("archetypes", {}).items() if g.get("matches", 0) >= min_matches}
    allon = onl.get("archetypes", {})
    fill = min(g["share"] for g in on.values()) if on else 1.0

    def wt(a):
        return allon[a]["share"] if a in allon else fill

    w_net = np.array([wt(a) for a in archs])
    w_net = w_net / w_net.sum()

    def net_strength(Pp, Gp):  # (..., pairs) -> (..., A) verdict's online-weighted strength
        P, G = cells(Pp, Gp, M1, M2, A)
        W = np.where(G > 0, P / np.maximum(G, 1e-9), 0.5)
        return W @ w_net

    s_net = net_strength(np_u.sum(-1), ng_u.sum(-1))
    bP, bG = boot_pairs(np_u, ng_u, B, rng)
    s_net_b = net_strength(bP, bG)  # (B, A)

    rows = {a: {"archetype": a, "share": allon.get(a, {}).get("share"), "real_wr": None, "real_se": None,
                "bot_wr": float(s_net[ai[a]]), "reality_gap": None, "reality_gap_ci": [None, None],
                "net_wr_s": None, "search_wr": None, "search_gain": None, "search_gain_ci": [None, None], "search_games": 0}
            for a in archs}
    for a in archs:
        if a not in on:
            continue
        g = on[a]
        k = ai[a]
        noise = rng.standard_normal(B) * g["wr_se"]
        rows[a].update(real_wr=g["wr"], real_se=g["wr_se"], reality_gap=float(g["wr"] - s_net[k]),
                       reality_gap_ci=ci(g["wr"] + noise - s_net_b[:, k]))

    srch = load_tag(mc, "search")
    s_info = None
    if srch is not None:
        sinfo, sres = srch
        s_info = {k: v for k, v in sinfo.items() if k not in ("pairs", "lists")}
        nidx = {m["name"]: k for k, m in enumerate(lists)}
        npair = {tuple(p): k for k, p in enumerate(ninfo["pairs"])}
        slists = sinfo["lists"]
        sarchs = [a for a in dict.fromkeys(m["arch"] for m in slists)]
        si = {a: k for k, a in enumerate(sarchs)}
        S = len(sarchs)
        sp_u, sg_u = unit_points(sres)
        keep, sab, n_src, n_flip = [], [], [], []
        for k, (i, j) in enumerate(sinfo["pairs"]):
            a, b = nidx.get(slists[i]["name"]), nidx.get(slists[j]["name"])
            if a is None or b is None:
                continue
            if (a, b) in npair:
                n_src.append(npair[(a, b)]), n_flip.append(False)
            elif (b, a) in npair:
                n_src.append(npair[(b, a)]), n_flip.append(True)
            else:
                continue
            keep.append(k)
            sab.append((si[slists[i]["arch"]], si[slists[j]["arch"]]))
        if keep:
            keep, n_src, n_flip = np.array(keep), np.array(n_src), np.array(n_flip)
            S1, S2 = incidence(sab, S)
            ws = np.array([wt(a) for a in sarchs])
            offd = ~np.eye(S, dtype=bool)

            def net_same(Pp, Gp):  # net results on the search pairs, oriented like the search pair
                p = Pp[..., n_src]
                g = Gp[..., n_src]
                return np.where(n_flip, g - p, p), g

            def gain(sP, sG, nP, nG):  # (..., pairs) -> (..., S) search WR, net WR, gain, games
                Ps, Gs = cells(sP, sG, S1, S2, S)
                Pn, Gn = cells(nP, nG, S1, S2, S)
                ok = (Gs > 0) & (Gn > 0) & offd
                Ws = np.where(ok, Ps / np.maximum(Gs, 1e-9), 0.0)
                Wn = np.where(ok, Pn / np.maximum(Gn, 1e-9), 0.0)
                wsum = (ok * ws).sum(-1)
                with np.errstate(invalid="ignore", divide="ignore"):
                    wr_s = (Ws * ws).sum(-1) / wsum
                    wr_n = (Wn * ws).sum(-1) / wsum
                return wr_s, wr_n, wr_s - wr_n, (Gs * ok).sum(-1)

            sp, sg = sp_u[keep], sg_u[keep]
            nP, nG = net_same(np_u.sum(-1), ng_u.sum(-1))
            wr_s, wr_n, gn, games = gain(sp.sum(-1), sg.sum(-1), nP, nG)
            bsP, bsG = boot_pairs(sp, sg, B, rng)
            nbP, nbG = net_same(bP, bG)
            _, _, gn_b, _ = gain(bsP, bsG, nbP, nbG)
            for a, k in si.items():
                if a not in rows or np.isnan(gn[k]):
                    continue
                rows[a].update(net_wr_s=float(wr_n[k]), search_wr=float(wr_s[k]), search_gain=float(gn[k]),
                               search_gain_ci=ci(gn_b[:, k]), search_games=int(games[k]))
    meta = dict(mc=os.path.relpath(mc, ROOT).replace(os.sep, "/"), update=ninfo.get("update"), ckpt=ninfo.get("ckpt"),
                net_pilot=ninfo.get("pilot"), search=s_info, online=os.path.relpath(online_path, ROOT).replace(os.sep, "/") if onl else None,
                online_window=f"{onl.get('since')}..{onl.get('until')}" if onl else None, online_players=onl.get("players"),
                online_min_matches=min_matches, boot=B, net_games=int(ng_u.sum()))
    return meta, [rows[a] for a in archs]


def decide(rows, min_gain, min_real, floor, cap):
    decks, targets = [], []
    for r in rows:
        why, score = [], 0.0
        g, glo = r["search_gain"], r["search_gain_ci"][0]
        if g is not None and glo is not None and glo >= 0 and g >= min_gain:
            why.append(f"search +{100 * g:.1f} pts [{100 * glo:+.1f}, {100 * r['search_gain_ci'][1]:+.1f}] over the net")
            score = max(score, g)
        q, qlo, qhi = r["reality_gap"], r["reality_gap_ci"][0], r["reality_gap_ci"][1]
        if q is not None and qlo is not None and q >= min_real and qlo > 0:
            why.append(f"real WR {100 * r['real_wr']:.1f}% vs bot {100 * r['bot_wr']:.1f}% (+{100 * q:.1f} pts [{100 * qlo:+.1f}, {100 * qhi:+.1f}])")
            score = max(score, q)
        if why:
            decks.append(dict(pattern=f"[0-9][0-9]_{r['archetype']}.txt", archetype=r["archetype"], weight=score,
                              search_gain=r["search_gain"], reality_gap=r["reality_gap"], why="; ".join(why)))
        elif q is not None and qhi is not None and q <= -min_real and qhi < 0:
            targets.append(dict(pattern=f"[0-9][0-9]_{r['archetype']}.txt", archetype=r["archetype"], reality_gap=q,
                                why=f"overrated: bot {100 * r['bot_wr']:.1f}% vs real WR {100 * r['real_wr']:.1f}% "
                                    f"({100 * q:+.1f} pts [{100 * qlo:+.1f}, {100 * qhi:+.1f}])"))
    if decks:  # weights proportional to the gap, clipped to [floor, cap], renormalised (a few rounds converge)
        w = np.array([d["weight"] for d in decks], float)
        w = w / w.sum()
        lo, hi = min(floor, 1.0 / len(w)), max(cap, 1.0 / len(w))
        for _ in range(20):
            w = np.clip(w, lo, hi)
            w = w / w.sum()
        for d, x in zip(decks, w):
            d["weight"] = round(float(x), 4)
        decks.sort(key=lambda d: -d["weight"])
    targets.sort(key=lambda d: d["reality_gap"])
    return decks, targets


def pts(x, signed=True):
    return "" if x is None else (f"{100 * x:+.1f}" if signed else f"{100 * x:.1f}")


def cis(c):
    return "" if c[0] is None else f"[{100 * c[0]:+.1f}, {100 * c[1]:+.1f}]"


def markdown(meta, rows, decks, targets, args):
    flagged = {d["archetype"] for d in decks}
    over = {d["archetype"] for d in targets}
    L = [f"# Pilot gap: {meta['mc']}", "",
         f"- net round robin: update {meta['update']}, {meta['net_games']:,} games; search: "
         + (f"`{meta['search']['pilot']}`" if meta["search"] else "none"),
         f"- real side: {meta['online'] or 'no online fields'} ({meta['online_window']}, {meta['online_players']} players, "
         f">= {meta['online_min_matches']} matches); {meta['boot']} bootstrap samples, 95% intervals",
         f"- distill flag: search gain lower bound >= 0 and >= {100 * args.min_gain:.0f} pts, or reality gap >= "
         f"{100 * args.min_real:.0f} pts with lower bound > 0. Overrated (reality gap <= -{100 * args.min_real:.0f} pts, upper bound < 0) "
         "-> exploiter targets", "",
         "| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |",
         "|---|---|---|---|---|---|---|---|---|"]
    order = sorted(rows, key=lambda r: -(r["share"] or 0))
    for r in order:
        a = r["archetype"]
        flag = "**distill**" if a in flagged else ("exploiter target" if a in over else "")
        L.append(f"| {a} | {pts(r['share'], False) + '%' if r['share'] is not None else '-'} | {pts(r['real_wr'], False)} | "
                 f"{pts(r['bot_wr'], False)} | {pts(r['reality_gap'])} {cis(r['reality_gap_ci'])} | {pts(r['net_wr_s'], False)} | "
                 f"{pts(r['search_wr'], False)} | {pts(r['search_gain'])} {cis(r['search_gain_ci'])} | {flag} |")
    L += ["", "## Distillation decks (distill_worker --decks)", ""]
    L += [f"- `{d['pattern']}` weight {d['weight']:.3f}: {d['why']}" for d in decks] or ["- none flagged"]
    L += ["", "## Exploiter targets (overrated by the net)", ""]
    L += [f"- `{d['pattern']}`: {d['why']}" for d in targets] or ["- none"]
    return "\n".join(L) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0], formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--mc", default=None, help="meta_check output dir (default: newest with games_net.npz)")
    ap.add_argument("--online", default="decks/limitless_online/meta.json")
    ap.add_argument("--online-min-matches", type=int, default=60)
    ap.add_argument("--out", default=None, help="JSON output (default <mc>/pilot_gap.json); markdown next to it (.md)")
    ap.add_argument("--boot", type=int, default=2000)
    ap.add_argument("--seed", type=int, default=20261110)
    ap.add_argument("--min-gain", type=float, default=0.08)
    ap.add_argument("--min-real", type=float, default=0.10)
    ap.add_argument("--floor", type=float, default=0.05, help="min weight of a flagged deck")
    ap.add_argument("--cap", type=float, default=0.40, help="max weight of a flagged deck")
    ap.add_argument("--quiet", action="store_true")
    args = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8")
    mc = rel(args.mc) if args.mc else newest_mc()
    if not mc or not os.path.isdir(mc):
        raise SystemExit(f"no meta_check dir ({args.mc or 'decks/meta_check/**/games_net.npz'})")
    meta, rows = analyse(mc, rel(args.online), args.online_min_matches, args.boot, args.seed)
    decks, targets = decide(rows, args.min_gain, args.min_real, args.floor, args.cap)
    out = rel(args.out) if args.out else os.path.join(mc, "pilot_gap.json")
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    doc = dict(meta, decks=decks, exploiter_targets=targets, archetypes=rows,
               thresholds=dict(min_gain=args.min_gain, min_real=args.min_real, floor=args.floor, cap=args.cap))
    with open(out + ".tmp", "w", encoding="utf-8") as f:
        json.dump(doc, f, indent=1)
    os.replace(out + ".tmp", out)
    md = markdown(meta, rows, decks, targets, args)
    with open(os.path.splitext(out)[0] + ".md", "w", encoding="utf-8") as f:
        f.write(md)
    if not args.quiet:
        print(md)
    print(f"PILOT_GAP {len(decks)} distill decks ({', '.join(d['archetype'] + '=' + format(d['weight'], '.2f') for d in decks) or 'none'}); "
          f"{len(targets)} exploiter targets ({', '.join(d['archetype'] for d in targets) or 'none'}) -> {os.path.relpath(out, ROOT)}")


if __name__ == "__main__":
    main()
