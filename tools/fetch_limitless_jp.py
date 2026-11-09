"""Japanese City League results from Limitless (limitlesstcg.com/tournaments/jp): archetype shares and decklists.

Japan plays the same Standard a set ahead of the English release, so City Leagues show the coming meta first.
Limitless shows a Japanese list with the English printings of its cards (same set codes / numbers as the
international lists, e.g. Talonflame ex = DLR 88 for Japanese M6); a card that has no English printing yet keeps
its Japanese set code, a /cards/jp/ link and the note "unreleased". Such a card is not legal in English Standard: it is never matched to the
pool (not even by name) and is reported; a list that contains one is still saved (pool_index null), and
tools/build_pool.py skips it like any list with a card outside the pool. Nothing is substituted.

    python -I tools/fetch_limitless_jp.py --days 14 --top 8 --lists kangaskhan-mega,talonflame
    python -I tools/fetch_limitless_jp.py --since 2026-11-01 --top 8          # every top-8 list since that day

Walks the City League ids down from the newest one on limitlesstcg.com/tournaments/jp until the dates fall out of
the window. Writes
  decks/limitless_jp/<tournament>/<place>_<Archetype>.json   (same format as decks/limitless/, plus date / event)
  decks/limitless_jp/meta.json   archetype shares over the top --share-top placings of every event in the window
                                 (from the tournament pages, no list download), and the cards outside the pool.
--lists: only download lists whose archetype icons include one of these Limitless icon names (default: all).
The Japanese lists stay out of decks/limitless/ (meta_check's per-tournament metrics there would be skewed by a
filtered subset); tools/build_pool.py converts them to decks/real/jp<tournament>/.
"""
import argparse
import collections
import datetime
import html
import importlib.util
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
_spec = importlib.util.spec_from_file_location("fetch_limitless", os.path.join(ROOT, "tools", "fetch_limitless.py"))
fl = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fl)

# icon name -> archetype word (Limitless names Japanese decks only by their two Pokémon icons)
ICON_NAMES = {"kangaskhan-mega": "Mega Kangaskhan", "rayquaza-mega": "Mega Rayquaza", "absol-mega": "Mega Absol",
              "lucario-mega": "Mega Lucario", "excadrill-mega": "Mega Excadrill", "zoroark": "N's Zoroark"}


def arche_name(icons):
    if not icons:
        return "Other"
    out = []
    for i in icons:
        if i in ICON_NAMES:
            out.append(ICON_NAMES[i])
        elif i.endswith("-mega"):
            out.append("Mega " + i[:-5].replace("-", " ").title())
        else:
            out.append(i.replace("-", " ").title())
    return " ".join(out)


def parse_date(s):
    m = re.search(r"(\d+)(?:st|nd|rd|th) (\w+) (\d{4})", s)
    return datetime.datetime.strptime(f"{m.group(1)} {m.group(2)} {m.group(3)}", "%d %B %Y").date() if m else None


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("--since", help="first day (YYYY-MM-DD); default: --days before the newest event")
    ap.add_argument("--days", type=int, default=14)
    ap.add_argument("--top", type=int, default=8, help="download the lists of the top N placings")
    ap.add_argument("--share-top", type=int, default=8, help="archetype shares over the top N placings")
    ap.add_argument("--lists", default="", help="comma-separated icon names: only download these archetypes' lists")
    ap.add_argument("--max-events", type=int, default=400)
    ap.add_argument("--data", default=os.path.join(ROOT, "external", "pokemon-tcg-data"))
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "standard_cards.json"))
    a = ap.parse_args()

    cache = os.path.join(ROOT, "external", "limitless")
    os.makedirs(cache, exist_ok=True)
    cm = fl.CardMatcher(a.data, a.pool)
    want = {x for x in a.lists.split(",") if x}
    # the index is always re-read (new events every weekend)
    idx_path = os.path.join(cache, "https_limitlesstcg_com_tournaments_jp.html")
    if os.path.exists(idx_path):
        os.remove(idx_path)
    idx = fl.get("https://limitlesstcg.com/tournaments/jp", cache)
    newest = max(int(t) for t in re.findall(r"/tournaments/jp/(\d+)", idx))

    since = datetime.date.fromisoformat(a.since) if a.since else None
    shares = collections.Counter()  # archetype -> top-N placings
    shares_t8 = collections.Counter()
    wins = collections.Counter()
    n_events = n_places = 0
    offpool = collections.defaultdict(lambda: {"lists": 0, "jp_only": False})
    by_mon = collections.Counter()  # icon -> top-N placings of decks showing it (Mega Kangaskhan in any pairing)
    saved = collections.Counter()
    ok = collections.Counter()
    events = []
    old_streak = 0
    for tid in range(newest, newest - a.max_events, -1):
        try:
            page = fl.get(f"https://limitlesstcg.com/tournaments/jp/{tid}", cache)
        except Exception as e:  # a missing id
            print(f"  jp/{tid}: {e}")
            continue
        title = html.unescape(re.search(r"<title>(.*?)</title>", page, re.S).group(1)).replace(" – Limitless", "").strip()
        info = re.search(r'class="infobox-line">(.*?)</div>', page, re.S)
        day = parse_date(html.unescape(re.sub(r"<[^>]+>", " ", info.group(1)))) if info else None
        if day is None:
            continue
        if since is None:
            since = day - datetime.timedelta(days=a.days - 1)
        if day < since:
            old_streak += 1
            if old_streak >= 10:  # ids are roughly chronological; stop after a run of older events
                break
            continue
        old_streak = 0
        if "City League" not in title:
            continue
        n_events += 1
        events.append({"id": tid, "event": title, "date": day.isoformat()})
        rows = re.findall(r"<tr>\s*<td>(\d+)</td>(.*?)</tr>", page, re.S)
        for place, row in rows:
            place = int(place)
            m = re.search(r"/decks/list/jp/(\d+)", row)
            icons = re.findall(r'class="pokemon"[^>]*alt="([^"]*)"', row)
            arche = arche_name(icons)
            if place <= a.share_top:
                shares[arche] += 1
                for i in set(icons):
                    by_mon[arche_name([i])] += 1
                n_places += 1
            if place <= 8:
                shares_t8[arche] += 1
            if place == 1:
                wins[arche] += 1
            if not m or place > a.top or (want and not want & set(icons)):
                continue
            cards = cm.parse_list(fl.get(f"https://limitlesstcg.com/decks/list/jp/{m.group(1)}", cache))
            for c in cards:
                if c["pool_index"] is None:
                    k = f"{c['name']} ({c['set']} {c['number']})"
                    offpool[k]["lists"] += 1
                    offpool[k]["jp_only"] = bool(c.get("jp_only"))
            out_dir = os.path.join(ROOT, "decks", "limitless_jp", str(tid))
            os.makedirs(out_dir, exist_ok=True)
            safe = re.sub(r"[^A-Za-z0-9]+", "_", arche).strip("_")
            json.dump({"placing": place, "archetype": arche, "list_id": "jp/" + m.group(1), "event": title, "date": day.isoformat(),
                       "cards": cards},
                      open(os.path.join(out_dir, f"{place:02d}_{safe}.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
            saved[arche] += 1
            ok[arche] += fl.in_pool(cards)
        print(f"jp/{tid}  {day}  {title[:44]:<44} winner {arche_name(re.findall(r'alt=\"([^\"]*)\"', rows[0][1])) if rows else '-'}")

    print(f"\n{n_events} City Leagues {since} .. {events[0]['date'] if events else '-'}; top-{a.share_top} archetype shares ({n_places} placings):")
    for k, n in shares.most_common(25):
        print(f"  {k:<34} {n:>4}  {n / max(n_places, 1):6.1%}   top-8 {shares_t8[k]:>4}   wins {wins[k]:>3}")
    print(f"\nby Pokémon (top-{a.share_top} placings of decks whose icons show it):")
    for k, n in by_mon.most_common(15):
        print(f"  {k:<34} {n:>4}  {n / max(n_places, 1):6.1%}")
    print(f"\nlists saved to decks/limitless_jp/: {sum(saved.values())} ({sum(ok.values())} fully in the pool)")
    for k, n in saved.most_common():
        print(f"  {k:<34} {n:>3}  in pool {ok[k]}")
    if offpool:
        print("\ncards outside the English pool (jp-only = no English printing yet, not legal in English Standard):")
        for k, v in sorted(offpool.items(), key=lambda kv: -kv[1]["lists"]):
            print(f"  {k:<44} {'jp-only' if v['jp_only'] else 'unmatched'}  in {v['lists']} lists")
    os.makedirs(os.path.join(ROOT, "decks", "limitless_jp"), exist_ok=True)
    json.dump({"since": since.isoformat() if since else None, "events": events, "share_top": a.share_top, "placings": n_places,
               "shares": dict(shares.most_common()), "by_pokemon": dict(by_mon.most_common()), "top8": dict(shares_t8.most_common()), "wins": dict(wins.most_common()),
               "lists_filter": sorted(want), "lists_saved": dict(saved.most_common()), "lists_in_pool": dict(ok),
               "outside_pool": dict(offpool)},
              open(os.path.join(ROOT, "decks", "limitless_jp", "meta.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
