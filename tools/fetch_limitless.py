"""Download a Limitless TCG tournament's top decklists and match every card to
the deduplicated Standard pool (data/standard_cards.json) by set code + number.

usage: python -I tools/fetch_limitless.py 584 583 --top 32
       python -I tools/fetch_limitless.py --recent 30 --top 32
writes decks/limitless/<tournament>/<place>_<archetype>.json, data/meta_cards.json, and prints coverage:
how many distinct cards these decks use = the cards the engine must implement first.
"""
import argparse
import collections
import glob
import html
import json
import os
import re
import sys
import time
import urllib.request

UA = {"User-Agent": "Mozilla/5.0 (ptcg-sim deck research)"}
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def get(url, cache):
    path = os.path.join(cache, re.sub(r"[^A-Za-z0-9]+", "_", url) + ".html")
    if os.path.exists(path):
        return open(path, encoding="utf-8").read()
    req = urllib.request.Request(url, headers=UA)
    text = urllib.request.urlopen(req, timeout=30).read().decode("utf-8")
    open(path, "w", encoding="utf-8").write(text)
    time.sleep(1.0)  # be polite
    return text


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("tournaments", nargs="*")
    ap.add_argument("--recent", type=int, default=0, help="use the N most recent tournaments on limitlesstcg.com/tournaments")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--top", type=int, default=32)
    ap.add_argument("--data", default=os.path.join(ROOT, "external", "pokemon-tcg-data"))
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "standard_cards.json"))
    a = ap.parse_args()

    cache = os.path.join(ROOT, "external", "limitless")
    os.makedirs(cache, exist_ok=True)
    # (ptcgo set code, number) -> printing id, and printing id -> pool index
    # (Limitless set code, number) -> printing id, over the public database + scraped sets.
    # Codes missing in the database are mapped by hand; for codes shared by two sets
    # (30C = me55 and me55c) the main set wins.
    manual = {"svp": "SVP"}
    extra = os.path.join(ROOT, "external", "extra-sets")
    by_code = {}
    for d in [a.data] + ([extra] if os.path.isdir(extra) else []):
        sets = {s["id"]: s.get("ptcgoCode") or manual.get(s["id"]) for s in json.load(open(os.path.join(d, "sets", "en.json"), encoding="utf-8"))}
        for f in sorted(glob.glob(os.path.join(d, "cards", "en", "*.json")), key=lambda f: (len(os.path.basename(f)), f), reverse=True):
            sid = os.path.splitext(os.path.basename(f))[0]
            code = sets.get(sid) or manual.get(sid)
            if not code:
                continue
            for c in json.load(open(f, encoding="utf-8")):
                by_code[(code, c["number"])] = c["id"]
    pool = json.load(open(a.pool, encoding="utf-8"))
    by_print = {pid: i for i, c in enumerate(pool) for pid in c["printings"]}
    by_name = collections.defaultdict(list)
    for i, c in enumerate(pool):
        by_name[c["name"]].append(i)

    tids = list(a.tournaments)
    if a.recent:
        idx = get("https://limitlesstcg.com/tournaments?show=50", cache)
        for t in re.findall(r'href="/tournaments/(\d+)"', idx):
            if t not in tids:
                tids.append(t)
        tids = tids[: a.recent]
    used = collections.Counter()  # pool index -> number of decks using it
    unmatched = collections.Counter()
    archetypes = collections.Counter()
    for tid in tids:
        out_dir = os.path.join(ROOT, "decks", "limitless", tid)
        os.makedirs(out_dir, exist_ok=True)
        page = get(f"https://limitlesstcg.com/tournaments/{tid}", cache)
        title = html.unescape(re.search(r"<title>(.*?)</title>", page, re.S).group(1)).strip()
        rows = re.findall(r'<tr data-rank="(\d+)"[^>]*data-deck="([^"]*)"[^>]*>(.*?)</tr>', page, re.S)
        entries = []
        for placing, deck_name, row in rows:
            m = re.search(r'href="/decks/list/(\d+)"', row)
            if m:
                entries.append((int(placing), m.group(1), html.unescape(deck_name)))
        entries = sorted(entries)[: a.top]
        n_lists = 0

        for placing, list_id, row in entries:
            t = get(f"https://limitlesstcg.com/decks/list/{list_id}", cache)
            arche = row or f"list{list_id}"
            cards = []
            for m in re.finditer(r'data-set="([^"]*)" data-number="([^"]*)".*?card-count">(\d+)<.*?card-name">(.*?)<', t, re.S):
                code, num, n, nm = m.group(1), m.group(2), int(m.group(3)), html.unescape(m.group(4)).strip()
                pid = by_code.get((code, num))
                idx = by_print.get(pid)
                if idx is None and len(by_name.get(nm, [])) == 1:
                    idx = by_name[nm][0]  # older printing of a legal trainer/energy, or basic energy
                if idx is None:
                    unmatched[f"{nm} ({code} {num})"] += 1
                cards.append({"count": n, "name": nm, "set": code, "number": num, "pool_index": idx})
            total = sum(c["count"] for c in cards)
            for c in cards:
                if c["pool_index"] is not None:
                    used[c["pool_index"]] += 1
            safe = re.sub(r"[^A-Za-z0-9]+", "_", arche).strip("_")
            json.dump({"placing": placing, "archetype": arche, "list_id": list_id, "cards": cards},
                      open(os.path.join(out_dir, f"{placing:02d}_{safe}.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
            n_lists += 1
            archetypes[arche] += 1
            if a.verbose:
                print(f"  #{placing:<3} {arche:<34} {total} cards, {len(cards)} distinct")
        print(f"{tid:>4}  {title[:48]:<48} {n_lists:>3} lists   running distinct cards: {len(used)}")

    kinds = collections.Counter(pool[i]["supertype"] for i in used)
    print(f"\ndistinct cards used across these decks: {len(used)}  {dict(kinds)}")
    print("most played:", ", ".join(f"{pool[i]['name']} ({n})" for i, n in used.most_common(15)))
    if unmatched:
        print("unmatched (not in Standard pool):", dict(unmatched))
    print("archetypes (lists):", ", ".join(f"{k} {v}" for k, v in archetypes.most_common(20)))
    json.dump({"tournaments": tids, "decks_using": {str(i): n for i, n in used.most_common()},
               "archetypes": dict(archetypes.most_common())},
              open(os.path.join(ROOT, "data", "meta_cards.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
