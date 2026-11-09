"""Download a Limitless TCG tournament's top decklists and match every card to
the deduplicated Standard pool (data/standard_cards.json) by set code + number.

usage: python -I tools/fetch_limitless.py 584 583 --top 32
       python -I tools/fetch_limitless.py --recent 30 --top 32
writes decks/limitless/<tournament>/<place>_<archetype>.json, data/meta_cards.json, and prints coverage:
how many distinct cards these decks use = the cards the engine must implement first.

A tournament of another card pool (pre-rotation Standard with the G regulation mark, Expanded) is detected by
its lists: when fewer than half of them fit the pool, the lists go to decks/limitless_offformat/<tournament>/
instead, so build_pool / meta_check / training only see the current format. --recent skips Expanded events.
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


class CardMatcher:
    """(Limitless set code, number) -> Standard pool index, over the public database + scraped sets.

    Codes missing in the database are mapped by hand (the database calls the SV promos "PR-SV", Limitless "SVP");
    for codes shared by two sets (30C = me55 and me55c) the main set wins. A printing outside the pool (an older,
    rotated printing of a still-legal trainer / energy) falls back to the pool card of the same name."""
    MANUAL = {"svp": "SVP"}

    def __init__(self, data, pool_path):
        extra = os.path.join(ROOT, "external", "extra-sets")
        self.by_code = {}
        for d in [data] + ([extra] if os.path.isdir(extra) else []):
            sets = {s["id"]: self.MANUAL.get(s["id"]) or s.get("ptcgoCode")
                    for s in json.load(open(os.path.join(d, "sets", "en.json"), encoding="utf-8"))}
            for f in sorted(glob.glob(os.path.join(d, "cards", "en", "*.json")), key=lambda f: (len(os.path.basename(f)), f), reverse=True):
                sid = os.path.splitext(os.path.basename(f))[0]
                code = sets.get(sid) or self.MANUAL.get(sid)
                if not code:
                    continue
                for c in json.load(open(f, encoding="utf-8")):
                    self.by_code[(code, c["number"])] = c["id"]
        self.pool = json.load(open(pool_path, encoding="utf-8"))
        self.by_print = {pid: i for i, c in enumerate(self.pool) for pid in c["printings"]}
        self.by_name = collections.defaultdict(list)
        for i, c in enumerate(self.pool):
            self.by_name[c["name"]].append(i)

    def match(self, code, num, name):
        idx = self.by_print.get(self.by_code.get((code, num)))
        if idx is not None:
            return idx
        cands = self.by_name.get(name, [])
        if len(cands) == 1:
            return cands[0]  # older printing of a legal trainer/energy, or basic energy
        if cands and all(self.pool[i]["supertype"] != "Pokémon" for i in cands):
            # same-name trainers that differ only by reminder text in the database (Energy Retrieval: rsv10pt5-82
            # repeats the Item rule, me4-108 does not): the one with the shortest text
            return min(cands, key=lambda i: (len(" ".join(self.pool[i]["rules"])), i))
        return None

    def parse_list(self, page):
        """Decklist page -> [{count, name, set, number, pool_index[, jp_only]}]. A Japanese list shows a card that has
        no English printing yet with its Japanese set code, a link to /cards/jp/... and the annotation "unreleased"
        (the name is Limitless' translation): "jp_only" is set and the card is never matched to the pool, not even by
        name."""
        cards = []
        pat = (r'data-set="([^"]*)" data-number="([^"]*)"[^>]*>\s*<a class="card-link" href="([^"]*)".*?card-count">(\d+)<'
               r'.*?card-name">(.*?)<(.*?)</div>')
        for m in re.finditer(pat, page, re.S):
            code, num, href, n, nm = m.group(1), m.group(2), m.group(3), int(m.group(4)), html.unescape(m.group(5)).strip()
            jp_only = "/cards/jp/" in href or "unreleased" in m.group(6)
            c = {"count": n, "name": nm, "set": code, "number": num, "pool_index": None if jp_only else self.match(code, num, nm)}
            if jp_only:
                c["jp_only"] = True
            cards.append(c)
        return cards


def in_pool(cards):
    return all(c["pool_index"] is not None for c in cards) and sum(c["count"] for c in cards) == 60


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    ap = argparse.ArgumentParser()
    ap.add_argument("tournaments", nargs="*")
    ap.add_argument("--recent", type=int, default=0, help="use the N most recent Standard tournaments on limitlesstcg.com/tournaments")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--top", type=int, default=32)
    ap.add_argument("--data", default=os.path.join(ROOT, "external", "pokemon-tcg-data"))
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "standard_cards.json"))
    a = ap.parse_args()

    cache = os.path.join(ROOT, "external", "limitless")
    os.makedirs(cache, exist_ok=True)
    cm = CardMatcher(a.data, a.pool)
    pool = cm.pool

    tids = list(a.tournaments)
    if a.recent:
        idx = get("https://limitlesstcg.com/tournaments?show=50", cache)
        # Standard only (the index tags each row with data-format; Expanded events are skipped)
        for fmt, t in re.findall(r'data-format="([^"]*)".*?href="/tournaments/(\d+)"', idx, re.S):
            if fmt == "standard" and t not in tids:
                tids.append(t)
        tids = tids[: a.recent]
    used = collections.Counter()  # pool index -> number of decks using it
    unmatched = collections.Counter()
    archetypes = collections.Counter()
    off = []
    for tid in tids:
        page = get(f"https://limitlesstcg.com/tournaments/{tid}", cache)
        title = html.unescape(re.search(r"<title>(.*?)</title>", page, re.S).group(1)).strip()
        # "Temporal Forces - X" = the current Standard (TEF onward), "Scarlet & Violet - X" = before the April 2026
        # rotation; Japanese events show no format, so the card pool decides (below)
        info = re.search(r'class="infobox-line">(.*?)</div>', page, re.S)
        info = " ".join(html.unescape(re.sub(r"<[^>]+>", " ", info.group(1))).split()) if info else ""
        rows = re.findall(r'<tr data-rank="(\d+)"[^>]*data-deck="([^"]*)"[^>]*>(.*?)</tr>', page, re.S)
        entries = []
        for placing, deck_name, row in rows:
            m = re.search(r'href="/decks/list/(\d+)"', row)
            if m:
                entries.append((int(placing), m.group(1), html.unescape(deck_name)))
        entries = sorted(entries)[: a.top]
        lists = []
        for placing, list_id, row in entries:
            t = get(f"https://limitlesstcg.com/decks/list/{list_id}", cache)
            lists.append((placing, row or f"list{list_id}", list_id, cm.parse_list(t)))
        n_ok = sum(in_pool(c) for _, _, _, c in lists)
        current = bool(lists) and n_ok >= 0.5 * len(lists)
        out_dir = os.path.join(ROOT, "decks", "limitless" if current else "limitless_offformat", tid)
        os.makedirs(out_dir, exist_ok=True)
        if not current:
            off.append(f"{tid} {title} ({info[:70]}): {n_ok}/{len(lists)} lists in the pool")
        for placing, arche, list_id, cards in lists:
            if current:
                for c in cards:
                    if c["pool_index"] is not None:
                        used[c["pool_index"]] += 1
                    else:
                        unmatched[f"{c['name']} ({c['set']} {c['number']})"] += 1
                archetypes[arche] += 1
            safe = re.sub(r"[^A-Za-z0-9]+", "_", arche).strip("_")
            json.dump({"placing": placing, "archetype": arche, "list_id": list_id, "cards": cards},
                      open(os.path.join(out_dir, f"{placing:02d}_{safe}.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
            if a.verbose:
                print(f"  #{placing:<3} {arche:<34} {sum(c['count'] for c in cards)} cards, {len(cards)} distinct")
        tag = "" if current else "   OTHER CARD POOL -> decks/limitless_offformat/"
        print(f"{tid:>4}  {title[:48]:<48} {len(lists):>3} lists, {n_ok:>3} in pool   running distinct cards: {len(used)}{tag}")

    kinds = collections.Counter(pool[i]["supertype"] for i in used)
    print(f"\ndistinct cards used across these decks: {len(used)}  {dict(kinds)}")
    print("most played:", ", ".join(f"{pool[i]['name']} ({n})" for i, n in used.most_common(15)))
    if unmatched:
        print("unmatched (not in Standard pool):", dict(unmatched))
    if off:
        print("other card pool (written to decks/limitless_offformat/):\n  " + "\n  ".join(off))
    print("archetypes (lists):", ", ".join(f"{k} {v}" for k, v in archetypes.most_common(20)))
    json.dump({"tournaments": [t for t in tids if os.path.isdir(os.path.join(ROOT, "decks", "limitless", t))],
               "decks_using": {str(i): n for i, n in used.most_common()},
               "archetypes": dict(archetypes.most_common())},
              open(os.path.join(ROOT, "data", "meta_cards.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
