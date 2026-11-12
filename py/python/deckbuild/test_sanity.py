"""Unit checks for deckbuild/sanity.py (energy canonicalisation, dead evolution cards, thin lines).

    python -I py/python/deckbuild/test_sanity.py
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from build import resolve  # noqa: E402
from arena import ptcg_py  # noqa: E402
from sanity import Sanity  # noqa: E402


def main():
    pool = resolve("data/real_cards.json")
    dt = ptcg_py.DeckTools(pool)
    san = Sanity(dt, pool)
    names = {}
    for i in range(dt.n_cards):
        names.setdefault(dt.card_info(i)["name"], i)

    def deck(*pairs):
        out = []
        for n, k in pairs:
            assert n in names, n
            out += [names[n]] * k
        return out

    ok = True

    def check(cond, msg):
        nonlocal ok
        print(("ok   " if cond else "FAIL ") + msg)
        ok &= bool(cond)

    # (a) basic Energy canonicalisation
    g1, g2 = names["Basic Grass Energy"], names["Grass Energy"]
    d = deck(("Basic Grass Energy", 6), ("Grass Energy", 12), ("Chikorita", 2))
    check(len(san.energy_split(d)) == 1, f"split Grass Energy detected (ids {g1}, {g2})")
    c = san.canon(d)
    check(c.count(san.canon_map[g1]) == 18 and not san.energy_split(c), f"canon: 18 Grass Energy under one id {san.canon_map[g1]}")
    check(sorted(san.canon(c)) == sorted(c), "canon is idempotent")
    for t, (c0, ids) in sorted(san.energy_groups.items()):
        if len(ids) > 1:
            print(f"     {t}: {ids} -> {c0} ({dt.card_info(c0)['name']})")

    # (b) dead cards
    r = san.check(deck(("Dudunsparce", 1), ("Dreepy", 4), ("Drakloak", 3), ("Dragapult ex", 2), ("Basic Psychic Energy", 8)))
    check([x["name"] for x in r["dead"]] == ["Dudunsparce"] and r["dead_copies"] == 1, f"Dudunsparce without Dunsparce is dead: {san.describe(r)}")
    r = san.check(deck(("Talonflame ex", 2), ("Mega Kangaskhan ex", 3), ("Rare Candy", 0), ("Basic Fire Energy", 8)))
    check(not r["dead"], f"Talonflame ex + Mega Kangaskhan ex is NOT dead (Excited Dive): '{san.describe(r)}'")
    r = san.check(deck(("Talonflame ex", 2), ("Dreepy", 3), ("Basic Fire Energy", 8)))
    check([x["name"] for x in r["dead"]] == ["Talonflame ex"], f"Talonflame ex with no Colorless Mega ex and no Fletchling is dead: {san.describe(r)}")
    r = san.check(deck(("Dreepy", 4), ("Dragapult ex", 2), ("Rare Candy", 3), ("Basic Psychic Energy", 8)))
    check(not r["dead"], f"Dragapult ex via Rare Candy from Dreepy (no Drakloak) is NOT dead: '{san.describe(r)}'")
    r = san.check(deck(("Dreepy", 4), ("Dragapult ex", 2), ("Basic Psychic Energy", 8)))
    check([x["name"] for x in r["dead"]] == ["Dragapult ex"], f"Dragapult ex without Drakloak and without Rare Candy is dead: {san.describe(r)}")
    r = san.check(deck(("Dragapult ex", 2), ("Rare Candy", 3), ("Basic Psychic Energy", 8)))
    check([x["name"] for x in r["dead"]] == ["Dragapult ex"], "Rare Candy without the Basic does not save Dragapult ex")
    r = san.check(deck(("Eevee ex", 2), ("Sylveon ex", 2), ("Basic Psychic Energy", 8)))
    check(not r["dead"], f"Sylveon ex from Eevee ex (Rainbow DNA alias) is NOT dead: '{san.describe(r)}'")

    # (c) thin lines
    r = san.check(deck(("Chikorita", 1), ("Bayleef", 2), ("Meganium", 2), ("Basic Grass Energy", 8)))
    check([x["evolution"] for x in r["thin"]] == ["Bayleef"], f"1-2-2 Meganium line flagged thin: {san.describe(r)}")
    r = san.check(deck(("Chikorita", 2), ("Bayleef", 2), ("Meganium", 2), ("Basic Grass Energy", 8)))
    check(not r["thin"] and not r["dead"], "2-2-2 Meganium line is clean")
    # (d) Energy swing vs the seed (day 3: 13 -> 18 Grass)
    seed = deck(("Basic Grass Energy", 13), ("Chikorita", 2))
    check(san.energy_swing(deck(("Basic Grass Energy", 18), ("Chikorita", 2)), seed) == "Energy 13 -> 18 vs seed", "13 -> 18 Energy flagged")
    check(san.energy_swing(deck(("Basic Grass Energy", 15), ("Chikorita", 2)), seed) == "", "13 -> 15 not flagged")
    check(san.basic_energy(deck(("Basic Grass Energy", 6), ("Grass Energy", 7), ("Chikorita", 2))) == 13, "both Grass ids count")
    print("ALL OK" if ok else "SOME CHECKS FAILED")
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
