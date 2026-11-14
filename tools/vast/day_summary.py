"""Reports for tools/vast/day.sh (stdlib only).

    python -I tools/vast/day_summary.py builtreport --tag TAG --verdict PASS|FAIL|NONE --exclude '["Crustle"]'
        -> decks/built/TAG/report.md: the co-training rounds + the final build's ranking, flagged when the meta check failed
    python -I tools/vast/day_summary.py summary --state /workspace/day.state --log /workspace/day.log \
        --out /workspace/day_summary.md --run py/python/train/runs/vast_next
        -> the day's summary: phase times, eval start -> end, behaviour / league highlights, meta check verdict +
           Spearman, top built decks with win rates, intervals and island origin, errors
"""
import argparse
import csv
import glob
import json
import os
import re
import time

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))


def read_state(path):
    st = {}
    if path and os.path.exists(path):
        for line in open(path, encoding="utf-8"):
            if "=" in line:
                k, v = line.rstrip("\n").split("=", 1)
                st[k] = v
    return st


def read_csv(path):
    if not os.path.exists(path):
        return []
    with open(path, encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def fnum(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return None


def fmt_t(epoch):
    return time.strftime("%Y-%m-%d %H:%M", time.localtime(int(epoch))) if epoch else "-"


def build_dirs(tag):
    base = os.path.join(ROOT, "decks", "built", tag)
    rounds = sorted(d for d in glob.glob(os.path.join(base, f"{tag}_r*")) if os.path.isdir(d))
    final = os.path.join(base, f"{tag}_final")
    return base, rounds, final if os.path.isdir(final) else None


def load_report(d):
    p = os.path.join(d, "report.json") if d else ""
    return json.load(open(p, encoding="utf-8")) if p and os.path.exists(p) else None


def deck_rows(rep, n=8):
    rows = [r for r in rep["ranked"] if not r.get("is_seed") and not r.get("is_meta")][:n]
    seeds = [r for r in rep["ranked"] if r.get("is_seed")]
    out = ["| # | deck | origin | island | win vs field | 95% CI | win vs meta only | search-verified |", "|---|---|---|---|---|---|---|---|"]
    for r in rows:
        v = f"{100 * r['verify']['win']:.1f}% ±{100 * r['verify']['ci95']:.1f} (n={r['verify']['games']})" if r.get("verify") else ""
        out.append(f"| {r['rank']} | {r['name'][:48]} | {r['origin']} | {r['island']} ({r['island_kind']}) | {100 * r['win']:.1f}% | "
                   f"±{100 * r['ci95']:.1f} | {100 * r['win_meta']:.1f}% ±{100 * r['ci95_meta']:.1f} | {v} |")
    if seeds:
        b = max(seeds, key=lambda r: r["score"])
        out.append(f"| (best human seed) | {b['name'][:48]} | {b['origin']} | {b['island']} ({b['island_kind']}) | {100 * b['win']:.1f}% | "
                   f"±{100 * b['ci95']:.1f} | {100 * b['win_meta']:.1f}% ±{100 * b['ci95_meta']:.1f} | |")
    return out


def bias_note(verdict, exclude):
    if verdict == "PASS":
        return []
    if verdict == "SKIPPED":
        return ["", "> Meta check skipped (META_CHECK=0)."]
    return ["", f"> **Results may be biased.** The meta check of this checkpoint did not pass ({verdict}): the net pilot "
            f"misjudges some archetypes, so the builder may favour decks the net plays well (or cannot play against) rather "
            f"than strong decks. Flagged (kept in the field at their real online share, not excluded): "
            f"{', '.join(json.loads(exclude or '[]')) or 'none'}. Trust only decks that beat their seed under every pilot below.", ""]


def verification_rows(rep):
    """Per-pilot built-minus-seed table + the conservative verification ranking of a build report (build.py)."""
    v = rep.get("verification") if rep else None
    if not v:
        return ["(no two-pilot verification in this build)"]
    pil = v["pilots"]
    L = ["Verification pilots: " + ", ".join(f"P{i} u{p['update']} ({os.path.basename(os.path.dirname(p['ckpt']))}/{os.path.basename(p['ckpt'])})"
                                             for i, p in enumerate(pil))
         + f"; raw net {v['net_games']} games + `{v['search']}` (seats {v['seats']}, target {v['search_games_target']}) per deck and pilot; "
           f"{v['minutes']:.0f} min.", "",
         "| built deck | seed | " + " | ".join(f"P{i} net | P{i} search" for i in range(len(pil))) + " | verdict |",
         "|" + "---|" * (3 + 2 * len(pil))]
    for d in v["built_vs_seed"]:
        cells = []
        for i in range(len(pil)):
            for mode in ("net", "search"):
                e = d["diffs"].get(f"{i}:{mode}")
                cells.append(f"{100 * e['mean']:+.1f} [{100 * (e['mean'] - 1.96 * e['se']):+.1f}, {100 * (e['mean'] + 1.96 * e['se']):+.1f}]"
                             + (f" n={e['games']}" if mode == "search" else "") if e and e.get("games") else "-")
        L.append(f"| {d['name'][:40]} | {(d['seed'] or 'none (scratch)')[:32]} | " + " | ".join(cells) + f" | **{d['verdict']}** |")
    L += ["", "| # | deck | role | conservative | " + " | ".join(f"P{i} search (n)" for i in range(len(pil))) + " | flags |",
          "|" + "---|" * (5 + len(pil))]
    for i, r in enumerate(v["rows"]):
        c = r.get("conservative")
        cells = []
        for pi in range(len(pil)):
            e = r["evals"].get(f"{pi}:search")
            cells.append(f"{100 * e['mean']:.1f}% ±{196 * e['se']:.1f} (n={e['games']})" if e and e.get("games") else "-")
        L.append(f"| {i + 1} | {r['name'][:44]} | {r['role']} | {f'{100 * c:.1f}%' if c is not None and c == c else '-'} | "
                 + " | ".join(cells) + f" | {r.get('flags') or ''} |")
    fc = rep.get("field_composition")
    if fc:
        L += ["", f"Field: {len({d['arch'] for d in fc['decks'] if d['kind'] == 'meta'})} real-meta archetypes "
              f"({100 * fc['info'].get('coverage', float('nan')):.0f}% of online entries, {fc['info'].get('source')}), builder elites "
              f"{100 * fc['elite_weight']:.1f}% (cap {100 * fc['elite_cap']:.0f}%)."]
    return L


def recommendation(rep):
    """Headline: a built deck counts only when it beat its seed under EVERY verification pilot (build.py verdict
    "IMPROVEMENT (all pilots)"); otherwise the best real list by the conservative verification ranking."""
    v = (rep or {}).get("verification")
    if not v:
        return ["", "## Recommendation", "", "No two-pilot verification in this build: no recommendation."]
    good = [d for d in v["built_vs_seed"] if str(d.get("verdict", "")).startswith("IMPROVEMENT")]
    L = ["", "## Recommendation", ""]
    if good:
        L.append(f"**Play the built deck {good[0]['name']}**: it beat its seed ({good[0].get('seed') or 'none'}) under every "
                 f"verification pilot ({len(good)} built deck(s) did).")
    else:
        real = [r for r in v["rows"] if r.get("role") in ("seed", "meta") and r.get("conservative") == r.get("conservative")]
        real.sort(key=lambda r: -(r.get("conservative") or 0))
        best = f"{real[0]['name']} ({100 * real[0]['conservative']:.1f}% conservative)" if real else "-"
        L.append(f"**No built deck beat its seed under every pilot**: the builder's changes are not shown to help. "
                 f"Best real list in the verification: {best}.")
    return L


def builtreport(a):
    base, rounds, final = build_dirs(a.tag)
    os.makedirs(base, exist_ok=True)
    L = [f"# Deck builder co-training: {a.tag}", "", f"- meta check verdict: **{a.verdict}** (`decks/meta_check/{a.tag}/report.md`)",
         f"- flagged archetypes (NOT excluded; in the field at their real share): {', '.join(json.loads(a.exclude or '[]')) or 'none'}"]
    L += bias_note(a.verdict, a.exclude)
    L += recommendation(load_report(final) or (load_report(rounds[-1]) if rounds else None))
    L += ["", "## Rounds", "", "| build | pilot update | gens | games | decks | search min | best built deck | win vs field |", "|---|---|---|---|---|---|---|---|"]
    for d in rounds + ([final] if final else []):
        rep = load_report(d)
        if not rep:
            L.append(f"| {os.path.basename(d)} | (no report) | | | | | | |")
            continue
        best = next((r for r in rep["ranked"] if not r.get("is_seed") and not r.get("is_meta")), None)
        L.append(f"| {rep['name']} | {rep.get('ckpt_update')} | {rep['gens']} | {rep['games']:,} | {rep['decks_evaluated']} | {rep['search_minutes']:.0f} | "
                 + (f"{best['name'][:40]} | {100 * best['win']:.1f}% ±{100 * best['ci95']:.1f} |" if best else "- | - |"))
    rep = load_report(final) or (load_report(rounds[-1]) if rounds else None)
    if rep:
        L += ["", f"## Verification of {rep['name']}: built minus seed per pilot (paired)", ""] + verification_rows(rep)
        L += ["", f"## Top built decks ({rep['name']}, final raw-net evaluation on fresh seeds)", ""] + deck_rows(rep, 10)
        L += ["", f"Deck lists and per-opponent numbers: `{os.path.relpath(os.path.join(base, rep['name']), ROOT).replace(os.sep, '/')}/report.md`."]
    else:
        L += ["", "No build produced a report."]
    with open(os.path.join(base, "report.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(L) + "\n")
    print(f"wrote {os.path.join(base, 'report.md')}")


def pilot_gap_table(path, title):
    """Markdown lines for a tools/pilot_gap.py JSON (distill decks, exploiter targets, the per-archetype gaps)."""
    p = path if os.path.isabs(path) else os.path.join(ROOT, path)
    if not path or not os.path.exists(p):
        return [f"### {title}", "", f"no pilot gap ({path or 'not run'})", ""]
    d = json.load(open(p, encoding="utf-8"))

    def pt(x):
        return "" if x is None else f"{100 * x:+.1f}"

    def ci(c):
        return "" if not c or c[0] is None else f" [{100 * c[0]:+.1f}, {100 * c[1]:+.1f}]"
    L = [f"### {title}", "", f"`{os.path.relpath(p, ROOT).replace(os.sep, '/')}`: meta check `{d.get('mc')}` (update {d.get('update')}), "
         f"online {d.get('online_window')}", "",
         "| archetype | reality gap (real - bot WR) | search gain (search - net WR) | distill weight | |", "|---|---|---|---|---|"]
    # hand-written deck files (decks/distill_next.json) name decks by file "pattern" instead of "archetype"
    def arch(x):
        return x.get("archetype") or re.sub(r"^\[0-9\]\[0-9\]_|\.txt$", "", x.get("pattern", "?"))
    dw = {arch(x): x.get("weight", "") for x in d.get("decks", [])}
    ex = {arch(x) for x in d.get("exploiter_targets", [])}
    rows = sorted(d.get("archetypes", []), key=lambda r: -max(abs(r.get("reality_gap") or 0), abs(r.get("search_gain") or 0)))
    for r in rows[:14]:
        a = r["archetype"]
        L.append(f"| {a} | {pt(r.get('reality_gap'))}{ci(r.get('reality_gap_ci'))} | {pt(r.get('search_gain'))}{ci(r.get('search_gain_ci'))} | "
                 f"{dw.get(a, '')} | {'**distill**' if a in dw else ('exploiter target' if a in ex else '')} |")
    return L + [""]


def next_day_sections(a, st, run):
    """vast_next2 day additions: pilot gaps (pre-day + after the meta check), distill worker, exploiter rotation, compile."""
    L = ["", "## Pilot gap (tools/pilot_gap.py; gaps in points, 95% intervals)", ""]
    L += pilot_gap_table(st.get("PILOT_PRE", ""), "Before the day (drove the distill worker's decks)")
    L += pilot_gap_table(st.get("PILOT_B", ""), "After this day's meta check")
    L += ["## Search distillation worker", ""]
    if st.get("DISTILL_ON") != "1":
        L.append("off (DISTILL=0, no worker file, or no flagged decks)")
    else:
        dd = a.distill_dir if os.path.isabs(a.distill_dir) else os.path.join(ROOT, a.distill_dir)
        files = [f for f in glob.glob(os.path.join(dd, "**", "*"), recursive=True) if os.path.isfile(f) and not f.endswith(".log")]
        size = sum(os.path.getsize(f) for f in files)
        L.append(f"output `{a.distill_dir}`: {len(files)} files, {size / 2**20:.1f} MB")
        wc = read_csv(os.path.join(dd, "worker.csv"))  # distill_worker.py's periodic log
        if wc:
            keys = [k for k in wc[-1] if wc[-1][k] not in ("", None)][:24]
            L += ["", f"worker.csv: {len(wc)} rows; last: " + ", ".join(f"{k} {wc[-1][k]}" for k in keys)]
        L += ["", "> Caveat (distill-branch smoke): at 16-64 sims the search does NOT find Slowking's Seek Inspiration (it "
              "follows the value net into other lines); the worker runs at --sims 128 and the trainer's distill weight is low. "
              "Check the Seek Inspiration counters in worker.csv before raising it."]
        lg = os.path.join(dd, "stdout.log")
        if os.path.exists(lg):
            tail = [ln.rstrip() for ln in open(lg, encoding="utf-8", errors="replace")][-6:]
            L += ["", "last worker log lines:", ""] + [f"    {x[:200]}" for x in tail]
        tr = read_csv(os.path.join(run, "train.csv"))
        dcols = [k for k in (tr[-1] if tr else {}) if k.startswith("distill")]
        if dcols:
            L += ["", "trainer distill columns (last update): " + ", ".join(f"{k} {tr[-1][k]}" for k in dcols)]
    L += ["", "## Exploiter rotation (one exploiter at a time)", ""]
    if a.rotation and os.path.exists(a.rotation):
        rl = [ln.rstrip() for ln in open(a.rotation, encoding="utf-8", errors="replace")]
        ev = [x for x in rl if "] sps trainer" not in x]
        L += [f"    {x[:220]}" for x in ev[-30:]]
        sp = [x for x in rl if "] sps trainer" in x]
        if sp:
            L += ["", f"trainer sps samples ({len(sp)}; first / last):", f"    {sp[0][:220]}", f"    {sp[-1][:220]}"]
    else:
        L.append("no rotation log")
    lg = os.path.join(run, "stdout.log")
    if os.path.exists(lg):
        cl = [ln.strip() for ln in open(lg, encoding="utf-8", errors="replace") if "[compile]" in ln]
        L += ["", "## torch.compile (ppo.compile)", ""] + ([f"    {x[:220]}" for x in cl[-6:]] or ["no [compile] lines (ppo.compile off)"])
    return L


def summary(a):
    st = read_state(a.state)
    run = os.path.join(ROOT, a.run) if not os.path.isabs(a.run) else a.run
    tag = st.get("TAG", "")
    L = [f"# Day summary: {tag or os.path.basename(run)}", "", "## Phases", "", "| phase | planned end | finished |", "|---|---|---|"]
    t0 = int(st.get("T0", 0) or 0)
    L.append(f"| start | {fmt_t(t0)} | |")
    for p, e, d in (("A training", "A_END", "A_DONE"), ("B meta check", "B_END", "B_DONE"), ("C deck builder", "C_END", "C_DONE")):
        L.append(f"| {p} | {fmt_t(st.get(e))} | {fmt_t(st.get(d))} |")
    L.append(f"| instance stop | {fmt_t(st.get('END'))} | {fmt_t(time.time())} (summary written) |")
    # ---- training eval
    ev = read_csv(os.path.join(run, "eval.csv"))
    L += ["", f"## Training eval (`{os.path.relpath(run, ROOT).replace(os.sep, '/')}/eval.csv`; day started at update {st.get('A_START_UPDATE', '?')})", ""]
    if ev:
        opps = list(dict.fromkeys(r["opponent"] for r in ev))
        first = {o: next(r for r in ev if r["opponent"] == o) for o in opps}
        last = {o: next(r for r in reversed(ev) if r["opponent"] == o) for o in opps}
        L += ["| opponent | start (update) | end (update) | change |", "|---|---|---|---|"]
        for o in opps:
            f, l_ = first[o], last[o]
            L.append(f"| {o} | {100 * float(f['win']):.1f}% [{100 * float(f['lo']):.0f}-{100 * float(f['hi']):.0f}] (u{f['update']}) | "
                     f"{100 * float(l_['win']):.1f}% [{100 * float(l_['lo']):.0f}-{100 * float(l_['hi']):.0f}] (u{l_['update']}) | "
                     f"{100 * (float(l_['win']) - float(f['win'])):+.1f} pp |")
    else:
        L.append("no eval.csv rows")
    # ---- behaviour
    bh = read_csv(os.path.join(run, "behaviour.csv"))
    L += ["", "## Behaviour (pilot-audit indicators, first -> last eval)", ""]
    if bh:
        keys = [k for k in bh[0] if k not in ("tag", "update", "env_steps", "behaviour_s") and fnum(bh[0][k]) is not None]
        pref = [k for k in ("crustle_ex_attacks_wasted", "slowking_seek_per_game", "honchkrow_mimicry_rate", "honchkrow_rf_ex_short") if k in keys]
        L += [f"(u{bh[0].get('update')} -> u{bh[-1].get('update')}, {len(bh)} evals; watch: crustle_ex_attacks_wasted should fall, "
              "slowking_seek_per_game rise)", "", "| indicator | first | last |", "|---|---|---|"]
        for k in pref + [k for k in keys if k not in pref][:16]:
            L.append(f"| {k}{' **' if k in pref else ''} | {fnum(bh[0][k]):.3f} | {fnum(bh[-1][k]):.3f} |")
    else:
        L.append("no behaviour.csv")
    tr = read_csv(os.path.join(run, "train.csv"))
    if tr:
        tail = tr[-20:]
        cols = [k for k in tr[-1] if k.startswith(("share_", "wr_exp_"))]
        vals = []
        for k in cols:
            xs = [fnum(r.get(k)) for r in tail if fnum(r.get(k)) is not None]
            if xs:
                vals.append(f"{k} {sum(xs) / len(xs):.3f}")
        L += ["", f"League at the end (mean of the last {len(tail)} updates, u{tr[-1].get('update')}): " + (", ".join(vals) or "-")]
    # ---- meta check
    L += ["", "## Meta check", ""]
    vj = os.path.join(ROOT, "decks", "meta_check", tag, "verdict.json")
    if tag and os.path.exists(vj):
        v = json.load(open(vj, encoding="utf-8"))
        ci = v.get("spearman_top8_ci") or [float("nan")] * 2
        L += [f"**{'PASS' if v['passed'] else 'FAIL'}** (update {v['update']}): Spearman vs top-8 share {v['spearman_top8']:+.2f} "
              f"[{ci[0]:+.2f}, {ci[1]:+.2f}], vs share {v['spearman_share']:+.2f}", ""]
        L += [f"- {'ok' if c['ok'] else 'FAIL'}: {c['name']} -- {c['value']}" for c in v["criteria"]]
        if v.get("online"):
            o = v["online"]
            L += [f"- Spearman vs real match WR (Limitless online {o['source']}, {o['players']} players, {o['n']} archetypes): "
                  f"{o['rho']:+.2f} [{o['ci'][0]:+.2f}, {o['ci'][1]:+.2f}]; largest gaps: "
                  + ", ".join(f"{a} {100 * g:+.0f} pp" for a, g in sorted(o["gaps"].items(), key=lambda x: -abs(x[1]))[:4])]
        if v.get("flagged"):
            L += ["- flagged: " + "; ".join(f"{k} ({w})" for k, w in v["flagged"].items())]
        L += ["", f"Report: `decks/meta_check/{tag}/report.md`"]
    else:
        L.append(f"no verdict ({st.get('B_VERDICT', 'phase B not run')})")
    # ---- built decks
    L += ["", "## Deck builder", ""]
    base, rounds, final = build_dirs(tag) if tag else (None, [], None)
    rep = load_report(final) or (load_report(rounds[-1]) if rounds else None)
    if rep:
        L += bias_note(st.get("B_VERDICT", "NONE"), st.get("C_EXCLUDE", "[]"))
        L += [f"{rep['name']}: pilot update {rep.get('ckpt_update')}, {rep['gens']} generations, {rep['games']:,} games, "
              f"{rep['decks_evaluated']} decks; rounds: {', '.join(os.path.basename(d) for d in rounds) or 'none'}", ""]
        L += verification_rows(rep) + ["", "Final raw-net ranking:", ""] + deck_rows(rep, 8)
        L += ["", f"Report: `decks/built/{tag}/report.md`"]
    else:
        L.append("no build report")
    L += next_day_sections(a, st, run)
    # ---- errors
    errs = [ln.rstrip() for ln in open(a.log, encoding="utf-8", errors="replace")] if os.path.exists(a.log) else []
    errs = [ln for ln in errs if "ERROR" in ln or "WARN" in ln]
    L += ["", f"## Errors / warnings in day.log: {len(errs)}", ""] + [f"    {e}" for e in errs[-15:]]
    with open(a.out, "w", encoding="utf-8") as f:
        f.write("\n".join(L) + "\n")
    print(f"wrote {a.out}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("what", choices=["builtreport", "summary"])
    ap.add_argument("--tag", default="")
    ap.add_argument("--verdict", default="NONE")
    ap.add_argument("--exclude", default="[]")
    ap.add_argument("--state", default="")
    ap.add_argument("--log", default="")
    ap.add_argument("--out", default="day_summary.md")
    ap.add_argument("--run", default="py/python/train/runs/vast_next")
    ap.add_argument("--rotation", default="", help="day.sh's day_rotation.log")
    ap.add_argument("--distill-dir", default="")
    a = ap.parse_args()
    builtreport(a) if a.what == "builtreport" else summary(a)


if __name__ == "__main__":
    main()
