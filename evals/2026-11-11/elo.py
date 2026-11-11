"""Bradley-Terry / Elo ratings from h2h.py's JSON lines (pairs between checkpoints only), anchored at u2291 = 0,
95% intervals by parametric bootstrap (binomial resampling of every pair's score)."""
import sys, json, math, site
sys.path.append(site.getusersitepackages())
import numpy as np

rows = [json.loads(l) for l in open(sys.argv[1])]
pairs = [r for r in rows if not r["b"].startswith("bot:")]
names = sorted({r["a"] for r in pairs} | {r["b"] for r in pairs})
ix = {n: i for i, n in enumerate(names)}
anchor = sys.argv[2] if len(sys.argv) > 2 else "u2291"


def fit(sc):
    r = np.zeros(len(names))
    for _ in range(2000):
        g = np.zeros(len(names)); h = np.zeros(len(names))
        for (i, j, n), s in zip(P, sc):
            p = 1 / (1 + 10 ** ((r[j] - r[i]) / 400))
            d = (s - n * p)
            w = n * p * (1 - p) * math.log(10) / 400
            g[i] += d; g[j] -= d; h[i] += w; h[j] += w
        step = g / np.maximum(h, 1e-9)
        r += step
        r -= r[ix[anchor]]
        if np.abs(step).max() < 1e-6:
            break
    return r


P = [(ix[r["a"]], ix[r["b"]], r["games"]) for r in pairs]
S = np.array([r["win"] * r["games"] for r in pairs])
r0 = fit(S)
rng = np.random.default_rng(0)
B = np.array([fit(np.array([rng.binomial(n, s / n) for (i, j, n), s in zip(P, S)])) for _ in range(300)])
lo, hi = np.percentile(B, [2.5, 97.5], axis=0)
print("| checkpoint | Elo (vs %s = 0) | 95%% CI |" % anchor)
print("|---|---|---|")
for n in sorted(names, key=lambda n: r0[ix[n]]):
    print(f"| {n} | {r0[ix[n]]:+.0f} | [{lo[ix[n]]:+.0f}, {hi[ix[n]]:+.0f}] |")
print()
print("| A | B | games | A win% | 95% CI | seat0/seat1 |")
print("|---|---|---|---|---|---|")
for r in rows:
    print(f"| {r['a']} | {r['b']} | {r['games']} | {100*r['win']:.1f} | [{100*r['lo']:.1f}, {100*r['hi']:.1f}] | {100*r['win_seat0']:.0f}/{100*r['win_seat1']:.0f} |")
