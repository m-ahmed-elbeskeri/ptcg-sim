"""Build the engine's real card pool (data/real_cards.json) from the deduplicated
Standard list plus hand-written effect overrides, and convert tournament lists
into engine deck files.

    python -I tools/build_pool.py

Inputs
  data/standard_cards.json         deduplicated Standard pool (tools/import_standard.py)
  data/effects/trainers.json       {"Card Name": {"effects": [...], "discard": 2, ...}}
  data/effects/trainers/*.json     more trainer overrides (merged in natural name order: new2 < new10; later files win)
  data/effects/energy.json         {"Card Name": {"provides": [...], "on_attach": [...], ...}}
  data/effects/energy_new*.json, data/effects/energy/*.json   more special-Energy overrides (same)
  data/effects/pokemon.json        {"key or name": {"attacks": {"Atk": {"effects": [...]}}, "ability": {...}}}
  data/effects/pokemon/*.json      more Pokémon overrides (same)
  decks/limitless/*/*.json         tournament lists (tools/fetch_limitless.py)
  decks/limitless_jp/*/*.json      Japanese City League lists (tools/fetch_limitless_jp.py) -> decks/real/jp<id>/

Every override may carry "approx": "why" — it is played as written but reported
as an approximation. Cards/attacks/abilities without an override are marked
"todo" (stats and base damage are still exact; only the text is missing).

Outputs
  data/real_cards.json, decks/real/<tournament>/<place>_<deck>.txt, data/coverage.json
"""
import collections
import glob
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TYPES = {"Grass", "Fire", "Water", "Lightning", "Psychic", "Fighting", "Darkness", "Metal", "Dragon", "Colorless"}
ENGINE_KEYS = {"stronger", "target_filter", "target_max_left", "effects", "discard", "first_turn", "provides", "provides_any", "any_if_basic", "on_attach", "on_damaged", "tags", "prizes", "optional",
               "modes", "action", "status_immune", "prize_reduce", "target_where", "target_min_energy", "opp_target_filter", "play_pair",
               # round 3
               "holder", "active_only", "hp_bonus", "prevent_effects", "provides_if", "provides_flex", "attach_only", "end_turn_discard", "boomerang", "damage_minus",
               "end_turn"}
# ability fields passed through to the engine besides "effects"/"trigger"
ABILITY_KEYS = ("limit", "limit_group", "optional", "active_only", "ko_only",
                # round 5 (F30 d): one or two triggers
                "triggers")
# attack fields passed through besides "effects"/"damage"
ATTACK_KEYS = ("free_if",)
# ---- round 5: each package adds the override keys it introduces to the sets above, below its anchor ----
# ---- R5 P1 ----
ATTACK_KEYS = ATTACK_KEYS + ("cost_if",)  # F32 §10: the cost while a condition holds
# ---- R5 P2 ----
ABILITY_KEYS = ABILITY_KEYS + ("no_stack", "watch")  # "doesn't stack" (set automatically from the text, P2-bugs 1); OnDamaged watch (F37)
ENGINE_KEYS |= {"ko_only", "attacker"}  # tool / energy on_damaged: only on a Knock Out / only for these attackers (F37)
# ---- R5 P3 ----
# Tool attacks (F47: "attacks" with name / cost / damage / effects, "user" filter), Ange Floette's "stadium_after"
ENGINE_KEYS |= {"attacks", "user", "stadium_after"}
# event-trigger abilities (F43): the Pokémon whose move fires AllyMovedUp
ABILITY_KEYS = ABILITY_KEYS + ("watch_moved",)
# ---- R5 P4 ----
ENGINE_KEYS |= {"no_recover"}  # GAP-B: Neutralization Zone
ABILITY_KEYS += ("no_stack",)  # F40: "The effect of <ability> doesn't stack"
# ---- R5 P5 ----
ENGINE_KEYS |= {"play_as"}  # F48: an Item played as a Pokémon (its twin card)
# override keys that are notes for the build, not engine fields
META_KEYS = {"approx", "_doc"}
# Pokémon override keys (besides the per-attack / ability keys)
POKEMON_KEYS = {"attacks", "ability", "tags", "prizes"}

PROBLEMS = []  # strict-mode findings (F55): unknown override keys; errors unless --lax


def check_keys(where, obj, allowed):
    """Strict loading (F55): an override key the build would silently drop is an error (a typo)."""
    for k in obj:
        if k not in allowed and k not in META_KEYS:
            PROBLEMS.append(f"{where}: unknown key {k!r}")


def load(path, default):
    p = os.path.join(ROOT, path)
    return json.load(open(p, encoding="utf-8")) if os.path.exists(p) else default


def merge(over, files, origin=None, base=None):
    """Merge each override file into `over` in order (later files win). With --only FILE, a group that contains
    FILE merges just that file; the other groups merge in full. `origin` (key -> file) records where each key
    came from; overrides of a key from an earlier file are listed as warnings (F55)."""
    # natural order: new2 < new4 < new10 (a plain sort would put new10 before new4 and let new4 win)
    files = sorted(files, key=lambda f: [int(t) if t.isdigit() else t for t in re.split(r"(\d+)", os.path.basename(f))])
    if ONLY and any(os.path.abspath(f) == os.path.abspath(ONLY) for f in files):
        files = [f for f in files if os.path.abspath(f) == os.path.abspath(ONLY)]
    if origin is None:
        origin = {}
    if base:
        for k in over:
            origin.setdefault(k, base)
    overrides = collections.defaultdict(list)
    for f in files:
        part = json.load(open(f, encoding="utf-8"))
        part.pop("_doc", None)
        name = os.path.relpath(f, os.path.join(ROOT, "data", "effects")).replace(os.sep, "/")
        for k in part:
            if k in origin and part[k] != over.get(k):
                overrides[(name, origin[k])].append(k)
            origin[k] = name
        over.update(part)
    for (later, earlier), keys in sorted(overrides.items()):
        print(f"warning: {later} overrides {earlier} for {len(keys)} key(s): {', '.join(keys)}")
    return origin


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    std = load("data/standard_cards.json", [])
    eff = os.path.join(ROOT, "data", "effects")
    tr_over = load("data/effects/trainers.json", {})
    tr_over.pop("_doc", None)
    merge(tr_over, glob.glob(os.path.join(eff, "trainers", "*.json")), base="trainers.json")
    # special Energy: energy.json, then energy_new*.json, then energy/*.json (later files override earlier ones)
    en_over = load("data/effects/energy.json", {})
    en_over.pop("_doc", None)
    origin = merge(en_over, glob.glob(os.path.join(eff, "energy_new*.json")), base="energy.json")
    merge(en_over, glob.glob(os.path.join(eff, "energy", "*.json")), origin)
    pk_over = load("data/effects/pokemon.json", {})
    pk_over.pop("_doc", None)
    merge(pk_over, glob.glob(os.path.join(eff, "pokemon", "*.json")), base="pokemon.json")
    for d in (tr_over, en_over, pk_over):
        d.pop("_doc", None)
    # strict keys (F55): every override key must be one the build passes to the engine
    for k, o in pk_over.items():
        check_keys(f"pokemon override {k}", o, POKEMON_KEYS)
        for an, a in o.get("attacks", {}).items():
            check_keys(f"pokemon override {k} attack {an!r}", a, {"effects", "damage", *ATTACK_KEYS})
        if "ability" in o:
            check_keys(f"pokemon override {k} ability", o["ability"], {"effects", "trigger", *ABILITY_KEYS})
    for kind, d in (("trainer", tr_over), ("energy", en_over)):
        for k, o in d.items():
            check_keys(f"{kind} override {k!r}", o, ENGINE_KEYS)
    if PROBLEMS:
        for m in PROBLEMS:
            print(("warning: " if LAX else "error: ") + m)
        if not LAX:
            print("strict build failed (pass --lax to drop unknown keys as before)")
            sys.exit(1)

    # names whose whole evolution line exists in the pool (drop lines rooted in e.g. Fossil items)
    stronger = load("data/effects/stronger.json", {})
    stronger.pop("_doc", None)
    names = {c["name"] for c in std}
    while True:
        bad = {c["name"] for c in std if c["supertype"] == "Pokémon" and c.get("evolvesFrom") and c["evolvesFrom"] not in names}
        # a name stays if at least one version of it is still valid
        ok = {c["name"] for c in std if not (c["supertype"] == "Pokémon" and c.get("evolvesFrom") and c["evolvesFrom"] not in names)}
        new = names & ok
        if new == names:
            break
        names = new
    out, status = [], {}  # status: key -> "exact" | "approx" | "todo"
    dropped = []
    approx_notes = {}
    for idx, c in enumerate(std):
        key = c["printings"][0]
        sub = c["subtypes"]
        e = {"id": key, "name": c["name"], "printings": c["printings"]}
        tags = []
        for s, t in (("ex", "ex"), ("MEGA", "mega"), ("Tera", "tera"), ("ACE SPEC", "ace_spec"), ("Ancient", "ancient"), ("Future", "future")):
            if s in sub:
                tags.append(t)
        state = "exact"
        if c["supertype"] == "Pokémon":
            e["kind"] = "Pokemon"
            e["stage"] = 2 if "Stage 2" in sub else 1 if "Stage 1" in sub else 0
            if e["stage"] > 0:
                if c["evolvesFrom"] not in names:
                    dropped.append(f"{c['name']} (evolves from {c['evolvesFrom']}, not in pool)")
                    continue
                e["from"] = c["evolvesFrom"]
            e["hp"] = c["hp"] or 10
            e["type"] = next((t for t in c["types"] if t in TYPES), "Colorless")
            w = [x["type"] for x in c["weaknesses"] if x["value"].startswith("×")]
            r = [x["type"] for x in c["resistances"] if x["value"].startswith("-")]
            if w:
                e["weakness"] = w[0]
            if r:
                e["resistance"] = r[0]
            e["retreat"] = c["retreat"]
            # an override may be keyed by any printing of the card (keys can change when reprints merge)
            ov = next((pk_over[p] for p in c["printings"] if p in pk_over), None) or pk_over.get(c["name"]) or {}
            atk_ov = ov.get("attacks", {})
            e["attacks"] = []
            for a in c["attacks"]:
                dmg = a.get("damage", "") or ""
                base = int(re.match(r"\d*", dmg).group(0) or 0)
                at = {"name": a["name"], "cost": [x for x in a.get("cost", []) if x in TYPES], "damage": base}
                text = a.get("text") or ""
                o = atk_ov.get(a["name"])
                if o is not None:
                    at["effects"] = o.get("effects", [])
                    if "damage" in o:
                        at["damage"] = o["damage"]
                    for k in ATTACK_KEYS:
                        if k in o:
                            at[k] = o[k]
                    if o.get("approx"):
                        state = "approx" if state == "exact" else state
                        approx_notes.setdefault(key, []).append(f"{a['name']}: {o['approx']}")
                elif text or re.search(r"[+×\-]", dmg):
                    at["todo"] = True
                    at["text"] = (dmg + " " + text).strip()
                    state = "todo"
                e["attacks"].append(at)
            if c["abilities"]:
                ab = c["abilities"][0]
                o = ov.get("ability")
                if o is not None:
                    e["ability"] = {"name": ab["name"], "effects": o.get("effects", [])}
                    if "trigger" in o and "triggers" in o:
                        PROBLEMS.append(f"pokemon override {key} ability: both 'trigger' and 'triggers'")
                    if o.get("trigger"):
                        e["ability"]["trigger"] = o["trigger"]
                    for k in ABILITY_KEYS:
                        if k in o:
                            e["ability"][k] = o[k]
                    if "doesn't stack" in (ab.get("text") or "") and "no_stack" not in o:  # R5 P2
                        e["ability"]["no_stack"] = True
                    if o.get("approx"):
                        state = "approx" if state == "exact" else state
                        approx_notes.setdefault(key, []).append(f"{ab['name']}: {o['approx']}")
                else:
                    e["ability"] = {"name": ab["name"], "effects": [], "todo": True, "text": ab.get("text", "")}
                    state = "todo"
            for k in ("tags", "prizes"):
                if k in ov:
                    e[k] = ov[k]
        elif c["supertype"] == "Trainer":
            kind = next((k for s, k in (("Item", "Item"), ("Supporter", "Supporter"), ("Pokémon Tool", "Tool"), ("Stadium", "Stadium")) if s in sub), "Item")
            e["kind"] = kind
            o = tr_over.get(c["name"])
            if o is None:
                e["todo"] = True
                e["text"] = " ".join(c["rules"])[:400]
                state = "todo"
            else:
                e.update({k: v for k, v in o.items() if k in ENGINE_KEYS})
                if o.get("approx"):
                    state = "approx"
                    approx_notes[key] = [o["approx"]]
        else:  # Energy
            e["kind"] = "Energy"
            if "Basic" in sub:
                t = c["name"].replace(" Energy", "").removeprefix("Basic ")
                e["basic"] = True
                e["provides"] = [t if t in TYPES else "Colorless"]
            else:
                o = en_over.get(c["name"])
                if o is None:
                    e["provides"] = ["Colorless"]
                    e["todo"] = True
                    e["text"] = " ".join(c["rules"])[:400]
                    state = "todo"
                else:
                    e.update({k: v for k, v in o.items() if k in ENGINE_KEYS})
                    if o.get("approx"):
                        state = "approx"
                        approx_notes[key] = [o["approx"]]
        if tags:
            e["tags"] = sorted(set(tags) | set(e.get("tags", [])))
        if key in stronger or c["name"] in stronger:
            e["stronger"] = True
        out.append(e)
        status[key] = state

    json.dump(out, open(OUT or os.path.join(ROOT, "data", "real_cards.json"), "w", encoding="utf-8"), indent=0, ensure_ascii=False)
    if OUT:
        print(f"wrote {OUT} ({len(out)} cards); skipped deck conversion")
        return
    keys_by_index = {i: c["printings"][0] for i, c in enumerate(std)}
    kept = {e["id"] for e in out}

    # ---- tournament decks -> engine deck files
    played = collections.Counter()
    n_ok = n_bad = 0
    deck_status = collections.Counter()
    # international lists (fetch_limitless.py) and Japanese City League lists (fetch_limitless_jp.py -> decks/real/jp<id>/)
    jp = sorted(glob.glob(os.path.join(ROOT, "decks", "limitless_jp", "*", "[0-9]*.json")))
    for f in sorted(glob.glob(os.path.join(ROOT, "decks", "limitless", "*", "[0-9]*.json"))) + jp:
        d = json.load(open(f, encoding="utf-8"))
        tid = ("jp" if f in jp else "") + os.path.basename(os.path.dirname(f))
        merged, ok = {}, True  # key -> [count, name]: two printings of one card (DLR 94 / 95) make one line
        for card in d["cards"]:
            k = keys_by_index.get(card["pool_index"])
            if k is None or k not in kept:
                ok = False
                break
            if k in merged:
                merged[k][0] += card["count"]
            else:
                merged[k] = [card["count"], card["name"]]
                played[k] += 1
        lines = [f"{n} {nm} [{k}]" for k, (n, nm) in merged.items()]
        if not ok or sum(c["count"] for c in d["cards"]) != 60:
            n_bad += 1
            continue
        n_ok += 1
        out_dir = os.path.join(ROOT, "decks", "real", tid)
        os.makedirs(out_dir, exist_ok=True)
        base = os.path.splitext(os.path.basename(f))[0]
        open(os.path.join(out_dir, base + ".txt"), "w", encoding="utf-8").write("\n".join(lines) + "\n")
        sts = {status[l.split("[")[-1][:-1]] for l in lines}
        deck_status["todo" if "todo" in sts else "approx" if "approx" in sts else "exact"] += 1

    # ---- coverage report
    total = collections.Counter(status.values())
    used = collections.Counter(status[k] for k in played)
    weighted = collections.Counter()
    for k, n in played.items():
        weighted[status[k]] += n
    wsum = sum(weighted.values()) or 1
    print(f"pool: {len(out)} cards   exact {total['exact']}   approx {total['approx']}   todo {total['todo']}   (dropped {len(dropped)})")
    print(f"tournament cards: {len(played)} distinct   exact {used['exact']}   approx {used['approx']}   todo {used['todo']}")
    print(f"  weighted by decks playing them: exact {weighted['exact'] / wsum:.0%}   approx {weighted['approx'] / wsum:.0%}   todo {weighted['todo'] / wsum:.0%}")
    print(f"tournament decks converted: {n_ok} (skipped {n_bad} with cards outside the pool)  ->  fully exact {deck_status['exact']}, with approximations {deck_status['approx']}, with todo cards {deck_status['todo']}")
    todo_play = sorted(((n, k) for k, n in played.items() if status[k] == "todo"), reverse=True)
    by_key = {e["id"]: e for e in out}
    print("most-played cards still todo:", ", ".join(f"{by_key[k]['name']} ({n})" for n, k in todo_play[:25]))
    json.dump({"status": status, "played": played, "approx": approx_notes, "dropped": dropped},
              open(os.path.join(ROOT, "data", "coverage.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)


ONLY = OUT = None
LAX = False
if __name__ == "__main__":
    # --only FILE: of the override group FILE belongs to (pokemon/*.json, trainers/*.json, energy_new*.json,
    # energy/*.json), merge just FILE; the other groups merge in full (trainers.json / energy.json / pokemon.json
    # are always loaded);
    # --out FILE: write the pool there;
    # --lax: unknown override keys are dropped with a warning instead of failing the build (F55)
    # (agents use both to validate their batch without touching shared outputs)
    args = sys.argv[1:]
    if "--only" in args:
        ONLY = args[args.index("--only") + 1]
    if "--out" in args:
        OUT = args[args.index("--out") + 1]
    # --lax: unknown override keys are warnings and dropped (the pre-R5 behaviour), for experiments
    LAX = "--lax" in args
    main()
