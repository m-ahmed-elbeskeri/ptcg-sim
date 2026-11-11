"""Q4 paired differences between candidate decks under the same pilot (same opponents / deal seeds / seats),
field weighted by Limitless online share (q4_weights.json) and unweighted; bootstrap over units."""
import sys, json, os, site, collections
sys.path.append(site.getusersitepackages())
import numpy as np
rows = [json.loads(l) for l in open(sys.argv[1])]
W = json.load(open(sys.argv[2]))
D = collections.defaultdict(dict)
for r in rows:
    for u, s, sc in zip(r["units"], r["cseat"], r["score"]):
        D[(r["tag"], os.path.basename(r["cand"]))][(os.path.basename(r["opp"]), u, s)] = sc
rng = np.random.default_rng(5)
B, S, G = "01_Hydrapple_ex_Meganium.txt", "22_Hydrapple.txt", "11_Dragapult.txt"
print("| pilot | comparison | weighting | diff (pp) | 95% CI |")
print("|---|---|---|---|---|")
for tag in sorted({t for t, _ in D}):
    for x, y in ((B, S), (B, G), (S, G)):
        if (tag, x) not in D or (tag, y) not in D:
            continue
        keys = [k for k in D[(tag, x)] if k in D[(tag, y)]]
        opps = sorted({k[0] for k in keys}); units = sorted({k[1] for k in keys})
        for wname in ("online-share", "equal"):
            w = np.array([W[o] if wname != "equal" else 1.0 for o in opps]); w /= w.sum()
            M = np.full((len(opps), len(units), 2), np.nan)
            for (o, u, s) in keys:
                M[opps.index(o), units.index(u), s] = D[(tag, x)][(o, u, s)] - D[(tag, y)][(o, u, s)]
            est = lambda m: float(np.sum(w * np.nanmean(m.reshape(len(opps), -1), axis=1)))
            p = est(M); bs = [est(M[:, rng.integers(0, len(units), len(units))]) for _ in range(2000)]
            print(f"| {tag} | {x[3:-4]} - {y[3:-4]} | {wname} | {100*p:+.1f} | [{100*np.percentile(bs,2.5):+.1f}, {100*np.percentile(bs,97.5):+.1f}] |")
# per-opponent table for the net pilots
print()
print("| opponent | online share | " + " | ".join(f"{t} {c[3:-4]}" for t in ("net_u3754", "net_u2291") for c in (B, S, G)) + " |")
print("|---|---|" + "---|" * 6)
for o in sorted(W, key=lambda o: -W[o]):
    cells = []
    for t in ("net_u3754", "net_u2291"):
        for c in (B, S, G):
            v = [sc for k, sc in D[(t, c)].items() if k[0] == o]
            cells.append(f"{100*np.mean(v):.0f}" if v else "")
    print(f"| {o[3:-4]} | {100*W[o]:.1f}% | " + " | ".join(cells) + " |")
