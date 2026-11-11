"""Q5 table from q5_eval.jsonl: each arm's win rate vs u3754 (2048 games) and the behaviour indicators (128 games
per matchup); differences vs the base arm with normal-approximation 95% intervals."""
import sys, json, math
rows = [json.loads(l) for l in open(sys.argv[1])]
by = {r["arm"]: r for r in rows}
K = ["crustle_win", "crustle_ex_attacks_wasted", "crustle_boss_on_crustle", "slowking_win", "slowking_seek_per_game",
     "slowking_seek_offered_per_game", "slowking_engine_discards_per_game", "honchkrow_win", "honchkrow_rf_ex_short",
     "honchkrow_rf_nonex_overkill", "honchkrow_mimicry_rate"]
arms = [a for a in ("u3754", "base", "rs", "lam") if a in by]
print("| metric | " + " | ".join(arms) + " |")
print("|---|" + "---|" * len(arms))
cell = lambda r: (f"{100*r['vs_ref']:.1f} [{100*r['lo']:.1f}, {100*r['hi']:.1f}]" if "vs_ref" in r else "50 (ref)")
print("| win% vs u3754 (2048 g) | " + " | ".join(cell(by[a]) for a in arms) + " |")
for k in K:
    v = [by[a]["behaviour"].get(k, "") for a in arms]
    print(f"| {k} | " + " | ".join(f"{x:.3f}" if isinstance(x, float) else str(x) for x in v) + " |")
print()
b = by.get("base")
for a in ("rs", "lam"):
    if a in by and b:
        p1, p0, n1, n0 = by[a]["vs_ref"], b["vs_ref"], by[a]["games"], b["games"]
        d = p1 - p0; se = math.sqrt(p1 * (1 - p1) / n1 + p0 * (1 - p0) / n0)
        line = f"- {a} - base: win% vs u3754 {100*d:+.1f} [{100*(d-1.96*se):+.1f}, {100*(d+1.96*se):+.1f}]"
        for k, n in (("slowking_win", 128), ("honchkrow_win", 128), ("crustle_win", 128)):
            q1, q0 = by[a]["behaviour"][k], b["behaviour"][k]
            se = math.sqrt(q1 * (1 - q1) / n + q0 * (1 - q0) / n)
            line += f"; {k} {100*(q1-q0):+.1f} [{100*(q1-q0-1.96*se):+.1f}, {100*(q1-q0+1.96*se):+.1f}]"
        print(line)
