"""Tables from sidepilot.py JSON lines: win% per (tag, candidate) over the field (opponents equally weighted unless
--weights), and the paired difference vs --base tag on the same (opponent, unit, seat) deals. 95% CIs: bootstrap
over units (both seats of a unit resampled together)."""
import sys, json, argparse, os, collections, site
sys.path.append(site.getusersitepackages())
import numpy as np

ap = argparse.ArgumentParser()
ap.add_argument("files", nargs="+")
ap.add_argument("--base", default=None)
ap.add_argument("--weights", default=None, help="json {opp basename: weight}")
ap.add_argument("--boot", type=int, default=2000)
a = ap.parse_args()
rows = [json.loads(l) for f in a.files for l in open(f)]
W = json.load(open(a.weights)) if a.weights else None
D = collections.defaultdict(dict)  # (tag, cand) -> {(opp, unit, seat): score}
X = collections.defaultdict(lambda: collections.Counter())
for r in rows:
    k = (r["tag"], os.path.basename(r["cand"]))
    for i, (u, s, sc) in enumerate(zip(r["units"], r["cseat"], r["score"])):
        D[k][(os.path.basename(r["opp"]), u, s)] = sc
    for key in ("seek", "seek_off", "rf", "mim", "mim_off", "dec"):
        if key in r:
            X[k][key] += sum(r[key])
    X[k]["games"] += len(r["score"])
rng = np.random.default_rng(1)


def stat(d, keys=None):
    keys = keys or list(d)
    opps = sorted({k[0] for k in keys})
    units = sorted({k[1] for k in keys})
    w = np.array([W.get(o, 0.0) if W else 1.0 for o in opps]); w = w / w.sum()
    M = np.full((len(opps), len(units), 2), np.nan)
    for (o, u, s) in keys:
        M[opps.index(o), units.index(u), s] = d[(o, u, s)]
    def est(m):
        per = np.nanmean(m.reshape(len(opps), -1), axis=1)
        return float(np.nansum(w * per))
    p = est(M)
    bs = [est(M[:, rng.integers(0, len(units), len(units))]) for _ in range(a.boot)]
    return p, np.percentile(bs, 2.5), np.percentile(bs, 97.5), len(keys)


print("| pilot tag | candidate | games | win% | 95% CI |" + (f" diff vs {a.base} [95%] |" if a.base else "") + " extra |")
print("|---|---|---|---|---|" + ("---|" if a.base else "") + "---|")
for (tag, cand) in sorted(D, key=lambda k: (k[1], k[0])):
    d = D[(tag, cand)]
    p, lo, hi, n = stat(d)
    line = f"| {tag} | {cand} | {n} | {100*p:.1f} | [{100*lo:.1f}, {100*hi:.1f}] |"
    if a.base:
        b = D.get((a.base, cand))
        if b and tag != a.base:
            ks = [k for k in d if k in b]
            diff = {k: d[k] - b[k] for k in ks}
            p2, lo2, hi2, n2 = stat(diff, ks)
            line += f" {100*p2:+.1f} [{100*lo2:+.1f}, {100*hi2:+.1f}] (n={n2}) |"
        else:
            line += " |"
    x = X[(tag, cand)]
    ex = []
    if x.get("seek_off"):
        ex.append(f"Seek/game {x['seek']/x['games']:.2f} (offered {x['seek_off']/x['games']:.2f})")
    if x.get("rf"):
        ex.append(f"RF/game {x['rf']/x['games']:.2f}")
    if x.get("mim_off"):
        ex.append(f"Mimicry {x['mim']}/{x['mim_off']}")
    print(line + " " + "; ".join(ex) + " |")
