"""Scrape a card set from Limitless TCG into pokemon-tcg-data format, for sets the
public card database doesn't have yet (e.g. Delta Reign, DLR).

    python -I tools/fetch_limitless_set.py DLR

Writes external/extra-sets/cards/en/<code>.json and external/extra-sets/sets/en.json.
tools/import_standard.py reads external/extra-sets automatically.
"""
import html
import json
import os
import re
import sys
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UA = {"User-Agent": "Mozilla/5.0 (ptcg-sim card research)"}
SYMBOL = {"G": "Grass", "R": "Fire", "W": "Water", "L": "Lightning", "P": "Psychic", "F": "Fighting",
          "D": "Darkness", "M": "Metal", "N": "Dragon", "C": "Colorless", "Y": "Fairy"}
CACHE = os.path.join(ROOT, "external", "limitless")


def get(url):
    path = os.path.join(CACHE, re.sub(r"[^A-Za-z0-9]+", "_", url) + ".html")
    if os.path.exists(path):
        return open(path, encoding="utf-8").read()
    t = urllib.request.urlopen(urllib.request.Request(url, headers=UA), timeout=30).read().decode("utf-8")
    open(path, "w", encoding="utf-8").write(t)
    time.sleep(0.7)
    return t


def clean(s):
    s = re.sub(r'<span class="copy-only">\[</span><span[^>]*>(\w)</span><span class="copy-only">\]</span>', lambda m: SYMBOL.get(m.group(1), m.group(1)), s)
    s = re.sub(r"<[^>]+>", "", s)
    return " ".join(html.unescape(s).split())


def parse(code, num, t):
    def one(pat):
        m = re.search(pat, t, re.S)
        return m.group(1) if m else ""

    title = clean(one(r'<p class="card-text-title">(.*?)</p>'))
    name = clean(one(r'<span class="card-text-name">(.*?)</span>'))
    typ = [x.strip() for x in clean(one(r'<p class="card-text-type">(.*?)</p>')).split(" - ") if x.strip()]
    super_ = typ[0] if typ else ""
    c = {"id": f"{code.lower()}-{num}", "name": name, "number": str(num), "set": code}
    c["regulationMark"] = (re.search(r"([A-Z]) Regulation Mark", t) or [None, None])[1]
    if super_.startswith("Pok"):
        c["supertype"] = "Pokémon"
        sub = []
        for x in typ[1:]:
            if x in ("Basic", "Stage 1", "Stage 2"):
                sub.append(x)
            if x.startswith("Evolves from"):
                c["evolvesFrom"] = x.replace("Evolves from", "").strip()
        if name.endswith(" ex"):
            sub.append("ex")
        if name.startswith("Mega "):
            sub.append("MEGA")
        parts = [p.strip() for p in title.split(" - ")]
        if len(parts) >= 3:
            c["types"] = [parts[1]]
            c["hp"] = re.sub(r"\D", "", parts[2])
        c["abilities"] = []
        for ab in re.findall(r'<div class="card-text-ability">(.*?)</div>', t, re.S):
            info = clean(one.__func__ if False else (re.search(r'card-text-ability-info">(.*?)</p>', ab, re.S) or [None, ""])[1])
            eff = clean((re.search(r'card-text-ability-effect">(.*?)</p>', ab, re.S) or [None, ""])[1])
            c["abilities"].append({"name": info.replace("Ability:", "").strip(), "text": eff, "type": "Ability"})
        c["attacks"] = []
        for at in re.findall(r'<div class="card-text-attack">(.*?)</div>', t, re.S):
            info_raw = (re.search(r'card-text-attack-info">(.*?)</p>', at, re.S) or [None, ""])[1]
            sym = (re.search(r'ptcg-symbol">(.*?)</span>', info_raw, re.S) or [None, ""])[1].strip()
            info = clean(re.sub(r'<span class="ptcg-symbol">.*?</span>', "", info_raw, flags=re.S))
            m = re.match(r"(.*?)\s*(\d+[+×x\-]?)?$", info)
            aname, dmg = (m.group(1).strip(), (m.group(2) or "").replace("x", "×")) if m else (info, "")
            eff = clean((re.search(r'card-text-attack-effect">(.*?)</p>', at, re.S) or [None, ""])[1])
            cost = [SYMBOL[s] for s in sym if s in SYMBOL] if sym not in ("0", "") else []
            c["attacks"].append({"name": aname, "cost": cost, "damage": dmg, "text": eff})
        wrr = clean(one(r'<p class="card-text-wrr">(.*?)</p>'))
        w = re.search(r"Weakness:\s*(\w+)", wrr)
        r = re.search(r"Resistance:\s*(\w+)", wrr)
        rt = re.search(r"Retreat:\s*(\d+)", wrr)
        c["weaknesses"] = [{"type": w.group(1), "value": "×2"}] if w and w.group(1) in SYMBOL.values() else []
        c["resistances"] = [{"type": r.group(1), "value": "-30"}] if r and r.group(1) in SYMBOL.values() else []
        c["retreatCost"] = ["Colorless"] * int(rt.group(1)) if rt else []
        rules = [clean(x) for x in re.findall(r'<div class="card-text-section">\s*<p>(.*?)</p>', t, re.S)]
        if any("Tera" in x for x in rules) or "Tera" in typ:
            sub.append("Tera")
        c["subtypes"] = sub
        c["rules"] = rules
    else:
        c["supertype"] = "Trainer" if super_.startswith("Trainer") else "Energy"
        sub = [x for x in typ[1:]]
        sub = ["Pokémon Tool" if x in ("Tool", "Pokémon Tool") else x for x in sub]
        c["subtypes"] = sub
        secs = re.findall(r'<div class="card-text-section">(.*?)</div>', t, re.S)
        c["rules"] = [clean(s) for s in secs[1:] if clean(s)]
        if any("ACE SPEC" in x for x in c["rules"]) and "ACE SPEC" not in sub:
            sub.append("ACE SPEC")
    return c


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    code = sys.argv[1].upper()
    idx = get(f"https://limitlesstcg.com/cards/{code}")
    set_name = html.unescape(re.search(r"<title>(.*?)</title>", idx, re.S).group(1)).split("(")[0].strip()
    nums = sorted(set(re.findall(rf'href="/cards/{code}/(\d+)"', idx)), key=int)
    cards = [parse(code, n, get(f"https://limitlesstcg.com/cards/{code}/{n}")) for n in nums]
    out = os.path.join(ROOT, "external", "extra-sets")
    os.makedirs(os.path.join(out, "cards", "en"), exist_ok=True)
    os.makedirs(os.path.join(out, "sets"), exist_ok=True)
    json.dump(cards, open(os.path.join(out, "cards", "en", code.lower() + ".json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    sp = os.path.join(out, "sets", "en.json")
    sets = json.load(open(sp, encoding="utf-8")) if os.path.exists(sp) else []
    sets = [s for s in sets if s["id"] != code.lower()]
    sets.append({"id": code.lower(), "name": set_name, "ptcgoCode": code, "releaseDate": "2026/11/01"})
    json.dump(sets, open(sp, "w", encoding="utf-8"), indent=1, ensure_ascii=False)
    kinds = {}
    for c in cards:
        kinds[c["supertype"]] = kinds.get(c["supertype"], 0) + 1
    print(f"{set_name} ({code}): {len(cards)} cards {kinds}; regulation marks {sorted(set(str(c.get('regulationMark')) for c in cards))}")
    for c in cards[:2] + [c for c in cards if c["supertype"] != "Pokémon"][:2]:
        print(json.dumps(c, ensure_ascii=False)[:500])


if __name__ == "__main__":
    main()
