"""Q3 pooled search gain: mean over candidate decks of the paired (search - net) difference, bootstrap over units."""
import sys, json, os, site, collections
sys.path.append(site.getusersitepackages())
import numpy as np
rows = [json.loads(l) for l in open(sys.argv[1])]
D = collections.defaultdict(dict)
for r in rows:
    for u, s, sc in zip(r["units"], r["cseat"], r["score"]):
        D[(r["tag"], os.path.basename(r["cand"]))][(os.path.basename(r["opp"]), u, s)] = sc
rng = np.random.default_rng(3)
for tag in ("s32", "s128", "s256"):
    for subset in (None, ("01_Slowking.txt", "02_Rocket_s_Honchkrow.txt")):
        cands = sorted({c for t, c in D if t == tag and (subset is None or c in subset)})
        if not cands:
            continue
        units = sorted({k[1] for c in cands for k in D[(tag, c)]})
        def est(us):
            vals = []
            for c in cands:
                d = [D[(tag, c)][k] - D[("net", c)][k] for k in D[(tag, c)] if k[1] in us for _ in range(list(us).count(k[1]))]
                vals.append(np.mean(d))
            return np.mean(vals)
        p = est(units)
        bs = [est(list(rng.choice(units, len(units)))) for _ in range(2000)]
        print(f"| {tag} | {', '.join(c[3:-4] for c in cands)} | {len(cands) * 48} | {100 * p:+.1f} | [{100 * np.percentile(bs, 2.5):+.1f}, {100 * np.percentile(bs, 97.5):+.1f}] |")
