"""Build the deduplicated Standard card list from pokemon-tcg-data.

Standard (2026-27): regulation marks H, I, J (+ any later mark) and basic Energy.
Reprints / alternate arts are merged when every gameplay-relevant field matches
(name, kind, HP, types, evolution, abilities, attacks, weakness, resistance,
retreat, rules text). The copy limit counts by NAME, so same-name cards with
different text stay separate entries but share a name.

usage: python -I tools/import_standard.py external/pokemon-tcg-data data/standard_cards.json
"""
import collections
import glob
import json
import os
import re
import sys

LEGAL_MARKS = {"H", "I", "J", "K", "L"}


def norm(x):
    """Text compared without case, whitespace or punctuation (reprints differ in formatting)."""
    if isinstance(x, str):
        return re.sub(r"[^0-9a-z×+]", "", x.lower().replace("pokémon", "pokemon"))
    if isinstance(x, (list, tuple)):
        return [norm(v) for v in x]
    if isinstance(x, dict):
        return {k: norm(v) for k, v in x.items()}
    return x


def key(c):
    """Gameplay identity of a card: everything that affects play, nothing cosmetic."""
    return json.dumps(norm(
        {
            "name": c["name"],
            "supertype": c.get("supertype"),
            "subtypes": sorted(c.get("subtypes") or []),
            "hp": c.get("hp"),
            "types": c.get("types"),
            "evolvesFrom": c.get("evolvesFrom"),
            "abilities": [(a.get("name"), a.get("type"), a.get("text")) for a in c.get("abilities") or []],
            "attacks": [(a.get("name"), a.get("cost"), a.get("damage"), a.get("text")) for a in c.get("attacks") or []],
            "weaknesses": c.get("weaknesses"),
            "resistances": c.get("resistances"),
            "retreat": len(c.get("retreatCost") or []),
            "rules": None,
        }) | {"rules": sorted({re.sub(r"^(tera|acespec)", "", norm(r)) for r in (c.get("rules") or [])})},
        sort_keys=True,
    )


def main(src, out):
    sys.stdout.reconfigure(encoding="utf-8")
    # the public database + sets scraped from Limitless (tools/fetch_limitless_set.py)
    extra = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "external", "extra-sets")
    printings = []
    for d in [src] + ([extra] if os.path.isdir(extra) else []):
        sets = {s["id"]: s for s in json.load(open(os.path.join(d, "sets", "en.json"), encoding="utf-8"))}
        for f in glob.glob(os.path.join(d, "cards", "en", "*.json")):
            set_id = os.path.splitext(os.path.basename(f))[0]
            for c in json.load(open(f, encoding="utf-8")):
                c["_set"] = set_id
                c["_release"] = sets.get(set_id, {}).get("releaseDate", "")
                printings.append(c)

    def legal(c):
        if c.get("regulationMark") in LEGAL_MARKS:
            return True
        return c.get("supertype") == "Energy" and "Basic" in (c.get("subtypes") or [])

    legal_names = {c["name"] for c in printings if legal(c)}
    # an older Trainer/Energy printing is playable if a same-name card is legal; it only matters
    # for dedup if its text differs, which we ignore (the legal printing defines the card)
    groups = collections.OrderedDict()
    for c in sorted(printings, key=lambda c: c["_release"], reverse=True):
        if not legal(c):
            continue
        k = key(c)
        g = groups.setdefault(k, {"card": c, "printings": []})
        g["printings"].append(c["id"])

    cards = []
    for g in groups.values():
        c = g["card"]
        cards.append(
            {
                "name": c["name"],
                "supertype": c.get("supertype"),
                "subtypes": c.get("subtypes") or [],
                "hp": int(c["hp"]) if str(c.get("hp", "")).isdigit() else None,
                "types": c.get("types") or [],
                "evolvesFrom": c.get("evolvesFrom"),
                "abilities": c.get("abilities") or [],
                "attacks": c.get("attacks") or [],
                "weaknesses": c.get("weaknesses") or [],
                "resistances": c.get("resistances") or [],
                "retreat": len(c.get("retreatCost") or []),
                "rules": c.get("rules") or [],
                "regulationMark": c.get("regulationMark"),
                "printings": g["printings"],
            }
        )
    cards.sort(key=lambda c: (c["supertype"], c["name"]))
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    json.dump(cards, open(out, "w", encoding="utf-8"), indent=1, ensure_ascii=False)

    n_print = sum(len(c["printings"]) for c in cards)
    by_type = collections.Counter(c["supertype"] for c in cards)
    names = collections.Counter(c["name"] for c in cards)
    sub = collections.Counter()
    for c in cards:
        if c["supertype"] == "Trainer":
            sub[next((s for s in c["subtypes"] if s in ("Item", "Supporter", "Stadium", "Pokémon Tool")), "other")] += 1
        if c["supertype"] == "Pokémon":
            sub["Pokémon " + next((s for s in c["subtypes"] if s in ("Basic", "Stage 1", "Stage 2")), "other")] += 1
    print(f"legal printings:        {n_print}")
    print(f"unique cards (by text): {len(cards)}")
    print(f"unique names:           {len(names)}")
    print("by supertype:", dict(by_type))
    print("breakdown:   ", dict(sorted(sub.items())))
    multi = sorted(((len(c["printings"]), c["name"]) for c in cards), reverse=True)[:10]
    print("most reprinted:", ", ".join(f"{n} {nm}" for n, nm in multi))
    same_name = sorted(((n, nm) for nm, n in names.items() if n > 1), reverse=True)[:10]
    print("names with several different versions:", ", ".join(f"{nm} ({n})" for n, nm in same_name))
    print(f"wrote {out}")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
