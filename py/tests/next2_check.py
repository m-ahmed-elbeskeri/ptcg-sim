"""Checks for the vast_next2 day pieces (CPU only, ~1 min):

    python -I py/tests/next2_check.py

1. tools/pilot_gap.py on a synthetic meta check: a planted search gain / reality gap is recovered with intervals that
   cover it, flags follow the thresholds (overrated decks -> exploiter targets, not distill), weights within [floor, cap]
2. ppo.compile: the option parses; "auto" is off without CUDA; the compiled forward (aot_eager backend, no triton
   needed) gives the eager outputs
3. configs/vast_next2.yaml + exploit_next2_*.yaml load: fixed bots 2% in total, adaptive floor 0.005, compile auto,
   exploiters target runs/vast_next2 with CUDA graphs
"""
import json
import os
import site
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
sys.path.insert(0, os.path.join(ROOT, "py", "python", "train"))
sys.path.insert(0, os.path.join(ROOT, "tools"))
if site.getusersitepackages() not in sys.path:
    sys.path.append(site.getusersitepackages())

import numpy as np  # noqa: E402

ok = True


def check(cond, msg):
    global ok
    print(("OK   " if cond else "FAIL ") + msg)
    ok &= bool(cond)


# ---------------------------------------------------------------------------- 1. pilot gap
import pilot_gap  # noqa: E402

rng = np.random.default_rng(5)
archs = ["Alpha", "Beta", "Gamma", "Delta"]
true_net = {"Alpha": 0.40, "Beta": 0.50, "Gamma": 0.50, "Delta": 0.60}   # each deck's win prob vs any other deck
lists = [{"arch": a, "name": f"{a} {k}", "path": f"decks/real/1/0{k}_{a}.txt"} for a in archs for k in range(2)]
pairs = [(i, j) for i in range(len(lists)) for j in range(i, len(lists))]


def games(p_first, units):
    """(units, 2) winner seats for a pair whose first list wins with prob p_first (game 0: first list in seat 0)."""
    w = rng.random((units, 2)) < p_first
    return np.stack([np.where(w[:, 0], 0, 1), np.where(w[:, 1], 1, 0)], 1).astype(np.int8)


def p_pair(a, b, table):
    if a == b:
        return 0.5
    return float(np.clip(0.5 + table[a] - table[b], 0.02, 0.98))


net_res = np.stack([games(p_pair(lists[i]["arch"], lists[j]["arch"], true_net), 400) for i, j in pairs])
# search: Alpha +12 pts better piloted, others as the net; only cross-archetype pairs
true_s = dict(true_net, Alpha=true_net["Alpha"] + 0.12)
s_pairs = [(i, j) for i, j in pairs if lists[i]["arch"] != lists[j]["arch"]]
s_res = np.stack([games(p_pair(lists[i]["arch"], lists[j]["arch"], true_s), 400) for i, j in s_pairs])
online = {"archetypes": {a: {"share": 0.25, "matches": 4000, "wr": w, "wr_se": 0.008}
                         for a, w in {"Alpha": 0.40, "Beta": 0.62, "Gamma": 0.38, "Delta": 0.60}.items()},
          "since": "x", "until": "y", "players": 1000}
with tempfile.TemporaryDirectory() as d:
    np.savez(os.path.join(d, "games_net.npz"), res=net_res)
    json.dump({"ckpt": "c", "update": 1, "pilot": "net", "units": 400, "seed": 0, "lists": lists, "pairs": pairs},
              open(os.path.join(d, "lists_net.json"), "w"))
    np.savez(os.path.join(d, "games_search.npz"), res=s_res)
    sl = list(range(len(lists)))  # search uses the same list objects (indices into its own lists)
    json.dump({"ckpt": "c", "update": 1, "pilot": "search", "units": 400, "seed": 0, "lists": [lists[i] for i in sl],
               "pairs": s_pairs}, open(os.path.join(d, "lists_search.json"), "w"))
    op = os.path.join(d, "online.json")
    json.dump(online, open(op, "w"))
    meta, rows = pilot_gap.analyse(d, op, 60, 400, 1)
    out = os.path.join(d, "pg.json")
    r = subprocess.run([sys.executable, "-I", os.path.join(ROOT, "tools", "pilot_gap.py"), "--mc", d, "--online", op,
                        "--out", out, "--boot", "300", "--quiet"], capture_output=True, text=True)
    check(r.returncode == 0 and os.path.exists(out) and os.path.exists(out[:-5] + ".md"), f"CLI writes json + md ({r.stderr[-200:]})")
    doc = json.load(open(out, encoding="utf-8")) if os.path.exists(out) else {}
by = {x["archetype"]: x for x in rows}
# net strength vs a uniform field incl. the 50% mirror: Alpha = mean(0.5, 0.4, 0.4, 0.3) = 0.40
check(abs(by["Alpha"]["bot_wr"] - 0.40) < 0.02, f"bot WR Alpha {by['Alpha']['bot_wr']:.3f} ~ 0.40")
g, gc = by["Alpha"]["search_gain"], by["Alpha"]["search_gain_ci"]
check(abs(g - 0.12) < 0.03 and gc[0] <= 0.12 <= gc[1] + 0.01, f"search gain Alpha {g:+.3f} {gc} ~ +0.12")
# search pilots both seats: Beta's games vs the better-piloted Alpha drop 12 pts -> Beta's gain ~ -12/3 = -4 pts
check(abs(by["Beta"]["search_gain"] + 0.04) < 0.03, f"search gain Beta {by['Beta']['search_gain']:+.3f} ~ -0.04")
q = by["Beta"]["reality_gap"]
check(abs(q - 0.12) < 0.03 and by["Beta"]["reality_gap_ci"][0] > 0, f"reality gap Beta {q:+.3f} ~ +0.12, lower bound > 0")
decks = {x["archetype"]: x for x in doc.get("decks", [])}
tg = {x["archetype"] for x in doc.get("exploiter_targets", [])}
check(set(decks) == {"Alpha", "Beta"}, f"distill decks {sorted(decks)} == Alpha (search) + Beta (underrated)")
check(tg == {"Gamma"}, f"exploiter targets {sorted(tg)} == Gamma (overrated: bot 50% vs real 38%)")
check(abs(sum(x["weight"] for x in decks.values()) - 1) < 1e-3 and all(0.05 - 1e-9 <= x["weight"] <= 0.5 for x in decks.values()),
      "weights sum to 1 within [floor, max(cap, 1/n)]")
check(all(x["pattern"] == f"[0-9][0-9]_{a}.txt" for a, x in decks.items()), "patterns [0-9][0-9]_<Arch>.txt")
w = pilot_gap.decide([dict(archetype=f"A{k}", search_gain=gn, search_gain_ci=[gn - 0.01, gn + 0.01], reality_gap=None,
                           reality_gap_ci=[None, None], real_wr=None, bot_wr=0.5) for k, gn in enumerate([0.5, 0.09, 0.09, 0.09, 0.09])],
                     0.08, 0.10, 0.05, 0.40)[0]
check(max(x["weight"] for x in w) <= 0.40 + 1e-3 and min(x["weight"] for x in w) >= 0.05, f"cap 0.40 holds: {[x['weight'] for x in w]}")

# ---------------------------------------------------------------------------- 2. compile option
import torch  # noqa: E402

from ppo import Compiler, compile_mode  # noqa: E402

check([compile_mode({"compile": v}) for v in (False, True, "auto", "true", "false", "off")] == ["off", "on", "auto", "on", "off", "off"],
      "compile_mode parses false/true/auto/strings; absent -> off")
check(compile_mode({}) == "off", "ppo.compile absent -> off")
net = torch.nn.Sequential(torch.nn.Linear(8, 16), torch.nn.Tanh(), torch.nn.Linear(16, 4))


class Wrap(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.n = net

    def forward(self, a, b):
        y = self.n(a)
        return y + b, y.sum(-1), None


m = Wrap()
c = Compiler(m, {"compile": "auto"}, torch.device("cpu"))
check(c.fwd_decided and c.train_decided and c.fwd is None, "auto without CUDA: off, eager")
c = Compiler(m, {"compile": True, "compile_backend": "aot_eager"}, torch.device("cpu"))
x = (torch.randn(5, 8), torch.randn(5, 4))
with torch.inference_mode():
    ref = m(*x)
    try:
        out = c.forward(m, x)
        out2 = c.forward(m, x)
    except Exception as e:  # noqa: BLE001
        out = out2 = (torch.zeros(1),) * 2
        print("compile error", e)
check(torch.allclose(ref[0], out[0], atol=1e-5) and torch.allclose(ref[1], out2[1], atol=1e-5), f"compiled forward == eager ({c.info['forward']})")

# ---------------------------------------------------------------------------- 3. configs
import exploit  # noqa: E402
import train  # noqa: E402

cfg = train.load_config(os.path.join(ROOT, "py", "python", "train", "configs", "vast_next2.yaml"))
check(cfg["name"] == "vast_next2" and abs(sum(cfg["league"]["bots"].values()) - 0.02) < 1e-9, f"vast_next2: bots {cfg['league']['bots']}")
check(cfg["league"]["adaptive_bots"]["floor"] == 0.005 and cfg["ppo"]["compile"] == "auto" and "distill" in cfg,
      "adaptive floor 0.005, ppo.compile auto, distill block present")
check(train.DEFAULTS["ppo"]["compile"] is False and exploit.DEFAULTS["ppo"]["compile"] is False, "ppo.compile default off")
for k in ("main", "crustle", "pilot"):
    e = exploit.load_config(os.path.join(ROOT, "py", "python", "train", "configs", f"exploit_next2_{k}.yaml"))
    check(e["name"] == f"nx2_{k}" and e["target"] == "runs/vast_next2/latest.pt" and e["out_dir"] == "runs/exploiters/vast_next2"
          and e["ppo"]["cuda_graphs"] is True, f"exploit_next2_{k}: target / out_dir / CUDA graphs")

print("ALL OK" if ok else "SOME CHECKS FAILED")
sys.exit(0 if ok else 1)
