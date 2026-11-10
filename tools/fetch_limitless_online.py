"""Limitless ONLINE tournaments (play.limitlesstcg.com): full fields with every entrant's archetype and match record.

    python -I tools/fetch_limitless_online.py                       # newest 50 Standard events, >= 32 players
    python -I tools/fetch_limitless_online.py --since 2026-11-05 --limit 100 --min-players 64

Unlike the top cuts in decks/limitless/ (which only rank archetypes against each other inside the cut), these give
the whole field: entry share and real match win rate per archetype, (W + T/2) / (W + L + T) over all its players'
Swiss matches (mirrors included, so a popular deck is pulled toward 50%). Writes decks/limitless_online/meta.json:
    {"since", "events": [...], "players", "archetypes": {Arch_Name: {"name", "players", "share", "wins", "losses",
     "ties", "matches", "wr", "wr_se"}}}
Archetype keys use the decks/ file-stem normalisation ("N's Zoroark" -> "N_s_Zoroark"). "Other" / no deck is skipped.
Used by tools/meta_weights.py (dealing shares) and meta_check.py verdict (bot strength vs real match win rate).
Polite: a generic User-Agent and one request per second.
"""
import argparse
import collections
import json
import math
import os
import re
import sys
import time
import urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
API = "https://play.limitlesstcg.com/api"
UA = "Mozilla/5.0 (compatible; ptcg-research-bot)"


def norm(name):
    return re.sub(r"[^A-Za-z0-9]+", "_", name).strip("_")


def get(url, last=[0.0]):  # noqa: B006  (rate limit state)
    dt = time.time() - last[0]
    if dt < 1.0:
        time.sleep(1.0 - dt)
    last[0] = time.time()
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.loads(r.read().decode("utf-8"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--limit", type=int, default=50, help="tournaments listed (newest first)")
    ap.add_argument("--since", default="", help="YYYY-MM-DD: only events on or after this date")
    ap.add_argument("--min-players", type=int, default=32)
    ap.add_argument("--format", default="STANDARD")
    ap.add_argument("--out", default="decks/limitless_online/meta.json")
    a = ap.parse_args()
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ts = get(f"{API}/tournaments?game=PTCG&format={a.format}&limit={a.limit}")
    ts = [t for t in ts if (t.get("players") or 0) >= a.min_players and (not a.since or t.get("date", "")[:10] >= a.since)]
    agg = collections.defaultdict(lambda: dict(name="", players=0, wins=0, losses=0, ties=0))
    events, total = [], 0
    for t in ts:
        try:
            st = get(f"{API}/tournaments/{t['id']}/standings")
        except Exception as e:  # noqa: BLE001
            print(f"  skip {t['id']} ({t.get('name')}): {type(e).__name__}: {e}")
            continue
        n = 0
        for p in st:
            d = (p.get("deck") or {}).get("name")
            r = p.get("record") or {}
            if not d or d == "Other":
                continue
            k = norm(d)
            g = agg[k]
            g["name"] = d
            g["players"] += 1
            for x in ("wins", "losses", "ties"):
                g[x] += int(r.get(x) or 0)
            n += 1
        total += n
        events.append(dict(id=t["id"], name=t.get("name"), date=t.get("date", "")[:10], players=t.get("players"), with_deck=n))
        print(f"  {t.get('date', '')[:10]} {t.get('players'):4d} players ({n} with a deck): {t.get('name')}")
    out = {}
    for k, g in sorted(agg.items(), key=lambda x: -x[1]["players"]):
        m = g["wins"] + g["losses"] + g["ties"]
        wr = (g["wins"] + 0.5 * g["ties"]) / m if m else float("nan")
        out[k] = dict(g, share=g["players"] / max(total, 1), matches=m, wr=wr,
                      wr_se=math.sqrt(wr * (1 - wr) / m) if m else float("nan"))
    path = os.path.join(ROOT, a.out)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    res = dict(fetched=time.strftime("%Y-%m-%d %H:%M"), since=min((e["date"] for e in events), default=None),
               until=max((e["date"] for e in events), default=None), events=events, players=total, archetypes=out)
    with open(path, "w", encoding="utf-8") as f:
        json.dump(res, f, indent=1, ensure_ascii=False)
    print(f"{len(events)} events, {total} players with a deck, {len(out)} archetypes -> {os.path.relpath(path, ROOT)}")
    for k, g in list(out.items())[:15]:
        print(f"  {g['name']:32s} {100 * g['share']:5.1f}%  WR {100 * g['wr']:5.1f}% ±{196 * g['wr_se']:.1f}  ({g['matches']} matches)")


if __name__ == "__main__":
    main()
