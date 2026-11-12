"""Deck-list sanity for the builder: canonical basic Energy ids, dead evolution cards, thin evolution lines.

Nothing here bans a legal trick: an Evolution card without its pre-evolution is only "dead" when the list has NO way
to put it into play -- not its own ability (Talonflame ex's Excited Dive / BenchSelfFromHand, Cinderace's
SetupActiveAnyStage, with the ability's Require condition satisfiable by the list, e.g. a Colorless Mega ex for
Talonflame ex), not Rare Candy (Stage 2 from a Basic that is in the list), not an alias (Eevee ex counts as "Eevee"
for evolutions, PassiveEvolvesInto), not a non-Pokemon card of that name (fossils). Dead copies cost a soft fitness
penalty in the builder and are flagged in its report; thin lines (one pre-evolution for >= 2 evolutions, or fewer
than half as many) are only flagged.

    san = Sanity(dt, pool_path)
    cards = san.canon(cards)          # identical basic Energy under different pool ids -> one id
    rep = san.check(cards)            # {"dead": [...], "dead_copies": n, "thin": [...], "energy_split": [...]}
"""
import collections
import json
import re

SELF_IN = ("BenchSelfFromHand", "SetupActiveAnyStage")


def _ops(x, out):
    if isinstance(x, dict):
        if "op" in x:
            out.append(x)
        for v in x.values():
            _ops(v, out)
    elif isinstance(x, list):
        for v in x:
            _ops(v, out)
    return out


class Sanity:
    def __init__(self, dt, pool_path):
        self.dt = dt
        with open(pool_path, encoding="utf-8") as f:
            cards = json.load(f)
        by_print, by_name = {}, collections.defaultdict(list)
        for c in cards:
            for p in [c["id"]] + c.get("printings", []):
                by_print.setdefault(p, c)
            by_name[c["name"]].append(c)
        labels = dt.labels()
        searchable = dt.searchable()
        self.n = dt.n_cards
        self.info = []
        egroups = collections.defaultdict(list)
        self.froms_of = collections.defaultdict(set)  # evolution name -> names it evolves from (any printing in the pool)
        for c in cards:
            if c.get("from"):
                self.froms_of[c["name"]].add(c["from"])
        for i in range(self.n):
            ci = dt.card_info(i)
            m = re.search(r"\[([^\]]+)\]\s*$", labels[i])
            j = by_print.get(m.group(1)) if m else None
            if j is None:
                cand = by_name.get(ci["name"], [])
                j = cand[0] if cand else {}
            ops = _ops(j.get("ability", {}), [])
            eff = _ops(j.get("effects", []), [])
            self_in, req = False, []
            for o in ops:
                if o["op"] in SELF_IN:
                    self_in = True
            if self_in:
                req = [o["cond"] for o in ops if o["op"] == "Require" and isinstance(o.get("cond"), dict) and o["cond"].get("c") == "InPlayHas"]
            alias = [o["filter"]["evolves_from"] for o in ops if o["op"] == "PassiveEvolvesInto" and isinstance(o.get("filter"), dict)
                     and o["filter"].get("evolves_from")]
            d = {"name": ci["name"], "pokemon": ci["pokemon"], "stage": int(ci["stage"] or 0) if ci["pokemon"] else None,
                 "from": j.get("from"), "type": j.get("type"), "tags": set(j.get("tags", [])), "ex": bool(ci["ex"]),
                 "self_in": self_in, "self_req": req, "alias": alias, "basic_energy": bool(ci["basic_energy"]),
                 "rare_candy": any(o["op"] == "RareCandy" for o in eff),
                 "rule_box": bool("ex" in j.get("tags", []) or "mega" in j.get("tags", [])),
                 # CopyAttack from the own deck (Seek Inspiration): its filter's cards are used without being played
                 "copy_src": [o.get("filter", {}) for a in j.get("attacks", []) for o in _ops(a, [])
                              if o["op"] == "CopyAttack" and o.get("from") in ("MillTop", "Deck", "OwnDeck", "Discard", "OwnDiscard")]}
            self.info.append(d)
            if d["basic_energy"]:
                t = re.sub(r"^Basic\s+", "", ci["name"]).replace(" Energy", "").strip()
                egroups[t].append(i)
        # canonical id per basic Energy type: the lowest searchable id ("Basic X Energy" sorts first in the pool)
        self.canon_map = list(range(self.n))
        self.energy_groups = {}
        for t, ids in egroups.items():
            srch = [i for i in ids if searchable[i]] or ids
            c0 = min(srch)
            self.energy_groups[t] = (c0, sorted(ids))
            for i in ids:
                self.canon_map[i] = c0
        self.non_canonical = [i for i in range(self.n) if self.canon_map[i] != i]

    # ------------------------------------------------------------------ energy
    def canon(self, cards):
        return sorted(self.canon_map[int(c)] for c in cards)

    def basic_energy(self, cards):
        """Number of basic Energy cards in a list."""
        return sum(1 for x in cards if self.info[int(x)]["basic_energy"])

    def energy_swing(self, cards, seed_cards, at=4):
        """'' or a flag when a built list's basic Energy count moved >= `at` from its seed's (day 3: 13 -> 18 Grass,
        a change the bot's own piloting may favour; review it by hand)."""
        a, b = self.basic_energy(cards), self.basic_energy(seed_cards)
        return f"Energy {b} -> {a} vs seed" if abs(a - b) >= at else ""

    def energy_split(self, cards):
        """[(type, {id: count})] for basic Energy types present under more than one pool id."""
        c = collections.Counter(int(x) for x in cards)
        out = []
        for t, (_, ids) in self.energy_groups.items():
            have = {i: c[i] for i in ids if c[i]}
            if len(have) > 1:
                out.append((t, have))
        return out

    # ------------------------------------------------------------------ evolutions
    def _match(self, flt, d):
        """CardFilter subset used by Require InPlayHas on self-benching abilities; unknown keys count as satisfied."""
        if not d["pokemon"]:
            return False
        for k, v in flt.items():
            if k == "type" and d["type"] != v:
                return False
            if k == "mega" and ("mega" in d["tags"]) != bool(v):
                return False
            if k == "ex" and d["ex"] != bool(v):
                return False
            if k == "tera" and ("tera" in d["tags"]) != bool(v):
                return False
            if k == "name" and d["name"] != v:
                return False
            if k == "name_has" and v not in d["name"]:
                return False
            if k == "stage" and d["stage"] != v:
                return False
            if k == "rule_box" and d["rule_box"] != bool(v):
                return False
            if k == "kind" and v != "Pokemon":
                return False
        return True

    def check(self, cards):
        cnt = collections.Counter(int(x) for x in cards)
        ids = list(cnt)
        info = self.info
        names_any = {info[i]["name"] for i in ids if not info[i]["pokemon"]}  # fossils etc. (play_as Basic)
        has_candy = any(info[i]["rare_candy"] for i in ids)
        reach = {}  # pokemon id -> reachable
        for i in ids:
            d = info[i]
            if not d["pokemon"]:
                continue
            ok = d["stage"] == 0
            if not ok and d["self_in"]:
                ok = all(any(self._match(r.get("filter", {}), info[k]) for k in ids if k != i or cnt[i] > 1) for r in d["self_req"])
            reach[i] = ok
        srcs = [f for i in ids for f in info[i]["copy_src"]]
        for i in reach:
            if not reach[i] and any(self._match(f, info[i]) for f in srcs):
                reach[i] = True  # an attack source for a deck-copying attack
        for _ in range(3):  # Basic -> Stage 1 -> Stage 2 fixpoint
            rnames = set(names_any)
            for i, ok in reach.items():
                if ok:
                    rnames.add(info[i]["name"])
                    rnames.update(info[i]["alias"])
            for i in ids:
                d = info[i]
                if not d["pokemon"] or reach[i]:
                    continue
                if d["from"] and d["from"] in rnames:
                    reach[i] = True
                elif d["stage"] == 2 and has_candy and d["from"] and any(b in rnames for b in self.froms_of.get(d["from"], ())):
                    reach[i] = True
        dead = []
        for i in ids:
            if info[i]["pokemon"] and not reach[i]:
                d = info[i]
                why = f"no {d['from']} in the list" + (" and no Rare Candy line" if d["stage"] == 2 else "") + ", no ability that puts it into play"
                dead.append({"id": i, "name": d["name"], "count": cnt[i], "stage": d["stage"], "why": why})
        # thin lines: evolution name -> copies; pre-evolution name -> copies
        by_name = collections.Counter()
        for i in ids:
            if info[i]["pokemon"] or info[i]["name"] in names_any:
                by_name[info[i]["name"]] += cnt[i]
                for a in info[i]["alias"]:
                    by_name[a] += cnt[i]
        evo = collections.Counter()
        frm = {}
        for i in ids:
            d = info[i]
            if d["pokemon"] and d["stage"] and d["from"] and not d["self_in"]:
                evo[d["name"]] += cnt[i]
                frm[d["name"]] = d["from"]
        thin = []
        stage_of = {info[i]["name"]: info[i]["stage"] for i in ids if info[i]["pokemon"]}
        for n, k in evo.items():
            pre = by_name.get(frm[n], 0)
            if has_candy and stage_of.get(n) == 2:  # Rare Candy line: the Basics count too (1-0-2 / 3-1-2 candy lines are normal)
                pre = max(pre, max((by_name.get(b, 0) for b in self.froms_of.get(frm[n], ())), default=0))
            if pre and k >= 2 and (pre == 1 or 2 * pre < k):
                thin.append({"evolution": n, "copies": k, "from": frm[n], "from_copies": pre})
        return {"dead": dead, "dead_copies": sum(x["count"] for x in dead), "thin": thin, "energy_split": self.energy_split(cards)}

    def describe(self, rep):
        """One-line flags for a report ('' when clean)."""
        parts = []
        for x in rep["dead"]:
            parts.append(f"DEAD {x['count']}x {x['name']} ({x['why']})")
        for x in rep["thin"]:
            parts.append(f"thin line {x['from_copies']} {x['from']} -> {x['copies']} {x['evolution']}")
        for t, have in rep["energy_split"]:
            parts.append(f"{t} Energy split over {len(have)} pool ids")
        return "; ".join(parts)
