"""Decklists from Limitless ONLINE tournaments (play.limitlesstcg.com), so archetypes that are big in the online field
but have few published top-cut lists (e.g. Mega Rayquaza) get enough lists in decks/real for training and the
meta-weighted deal.

    python -I tools/fetch_online_lists.py                 # events in decks/limitless_online/meta.json, top 6 per archetype
    python -I tools/fetch_online_lists.py --per-arch 10 --min-wins 4

For every event, each archetype's best-placed players' lists (up to --per-arch per event, players with at least
--min-wins match wins) are mapped to the Standard pool with tools/fetch_limitless.py's CardMatcher and written as
decks/limitless/online-<event id>/NN_<Archetype>.json (same format as fetch_limitless.py), which tools/build_pool.py
converts to decks/real/online-<event id>/. Lists with any card outside the pool are skipped.
Polite: a generic User-Agent and one request per second; standings are cached in external/limitless-online-cache/.
"""
import argparse
import json
import os
import re
import sys
import time
import urllib.request

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fetch_limitless import CardMatcher, in_pool  # noqa: E402

API = "https://play.limitlesstcg.com/api"
UA = "Mozilla/5.0 (compatible; ptcg-research-bot)"


def stem(name):
    return re.sub(r"[^A-Za-z0-9]+", "_", name).strip("_")


def get_json(url, cache):
    if os.path.exists(cache):
        return json.load(open(cache, encoding="utf-8"))
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=60) as r:
        data = json.loads(r.read().decode("utf-8"))
    os.makedirs(os.path.dirname(cache), exist_ok=True)
    json.dump(data, open(cache, "w", encoding="utf-8"))
    time.sleep(1.0)
    return data


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--meta", default=os.path.join(ROOT, "decks", "limitless_online", "meta.json"))
    ap.add_argument("--per-arch", type=int, default=6)
    ap.add_argument("--min-wins", type=int, default=3)
    ap.add_argument("--data", default=os.path.join(ROOT, "external", "pokemon-tcg-data"))
    ap.add_argument("--pool", default=os.path.join(ROOT, "data", "standard_cards.json"))
    a = ap.parse_args()
    meta = json.load(open(a.meta, encoding="utf-8"))
    cm = CardMatcher(a.data, a.pool)
    cache = os.path.join(ROOT, "external", "limitless-online-cache")
    saved = skipped = 0
    per_arch_total = {}
    for ev in meta["events"]:
        eid = ev["id"] if isinstance(ev, dict) else ev
        st = get_json(f"{API}/tournaments/{eid}/standings", os.path.join(cache, f"{eid}.json"))
        out_dir = os.path.join(ROOT, "decks", "limitless", f"online-{eid}")
        taken = {}
        for p in sorted(st, key=lambda p: int(p.get("placing") or 9999)):
            deck, dl = p.get("deck") or {}, p.get("decklist")
            arch = deck.get("name")
            if not arch or not dl or arch == "Other":
                continue
            rec = p.get("record") or {}
            if rec.get("wins", 0) < a.min_wins or taken.get(arch, 0) >= a.per_arch:
                continue
            cards = []
            for sec in ("pokemon", "trainer", "energy"):
                for c in dl.get(sec) or []:
                    cards.append({"count": int(c["count"]), "name": c["name"], "set": c.get("set", ""),
                                  "number": str(c.get("number", "")),
                                  "pool_index": cm.match(c.get("set", ""), str(c.get("number", "")), c["name"])})
            if not in_pool(cards):
                skipped += 1
                continue
            taken[arch] = taken.get(arch, 0) + 1
            per_arch_total[arch] = per_arch_total.get(arch, 0) + 1
            os.makedirs(out_dir, exist_ok=True)
            place = int(p.get("placing") or 0)
            fn = os.path.join(out_dir, f"{place:02d}_{stem(arch)}.json")
            json.dump({"placing": place, "archetype": arch, "list_id": f"online/{eid}/{p.get('player')}",
                       "event": ev.get("name", eid) if isinstance(ev, dict) else eid, "cards": cards},
                      open(fn, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
            saved += 1
    print(f"saved {saved} lists, skipped {skipped} (cards outside the pool)")
    for k, v in sorted(per_arch_total.items(), key=lambda kv: -kv[1])[:25]:
        print(f"  {v:4d}  {k}")


if __name__ == "__main__":
    main()
