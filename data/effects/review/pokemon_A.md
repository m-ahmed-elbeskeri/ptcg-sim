# Review A: data/effects/pokemon/batch1.json + batch2.json

Reviewer: independent rules review (read-only). Printed text from data/effects/todo/batch1.json / batch2.json;
semantics checked against src/cards.rs and src/engine.rs (attack_run / attack_pass0 / attack_pass1 /
attack_damage / checkup / can_evolve / feasible).

## Summary

| | Count |
|---|---|
| Cards reviewed | 92 (46 + 46; every todo id is encoded, no extras) |
| CORRECT | 89 |
| WRONG | 3 (all three are obsolete `approx` stubs: the op now exists) |
| Stronger than printed (card encoding) | 0 |
| Stronger than printed (engine behaviour, not fixable in JSON) | 2 (see Engine notes) |
| Gust inside an attack | 0 occurrences in these two files |

## WRONG cards

### sv7-58 Slowking: Seek Inspiration
- What's wrong: the encoding is an empty stub with `approx: "copying attacks not supported"`. Round 4 added
  `CopyAttack{from: MillTop}` ("discard the top card of my deck; copy from it if it matches"). Right now the attack does nothing.
  `MillTop` does not check `is_pokemon()` (only `OppTop` does), so put `kind: Pokemon` in the filter.
- Replacement:
```json
"sv7-58": {
 "attacks": {
  "Seek Inspiration": {
   "damage": 0,
   "effects": [
    {"op": "CopyAttack", "from": "MillTop", "filter": {"kind": "Pokemon", "rule_box": false}}
   ]
  }
 }
}
```

### sv8pt5-75 Eevee ex: Rainbow DNA
- What's wrong: the ability is an empty passive with an obsolete approx. `PassiveEvolvesInto{filter}` exists, and
  `can_evolve` honours it. Without it, nothing can evolve from "Eevee ex", because the name does not match
  "Eevee". The normal timing rule (not on the first turn or the turn it was played) still applies, as printed.
- Replacement:
```json
"sv8pt5-75": {
 "ability": {
  "trigger": "Passive",
  "effects": [
   {"op": "PassiveEvolvesInto", "filter": {"ex": true, "evolves_from": "Eevee"}}
  ]
 }
}
```

### sv8pt5-74 Eevee: Boosted Evolution
- What's wrong: the ability is an empty passive with an obsolete approx. `PassiveEvolveEarly` (with Require conditions)
  exists, and `can_evolve` checks it through `passive_on`, which evaluates the Requires. Reckless Charge is fine.
- Replacement:
```json
"sv8pt5-74": {
 "ability": {
  "trigger": "Passive",
  "effects": [
   {"op": "Require", "cond": {"c": "SelfActive"}},
   {"op": "PassiveEvolveEarly"}
  ]
 },
 "attacks": {
  "Reckless Charge": {"effects": [{"op": "SelfDamage", "amount": 10}]}
 }
}
```

## CORRECT

me2pt5-142 Fezandipiti ex, sv6-130 Dragapult ex, sv9-120 Dunsparce, sv8pt5-35 Duskull, sv8pt5-168 Bloodmoon Ursaluna ex,
sv8pt5-166 Raging Bolt ex, me1-54 Abra, sv6-53 Froslass (encoding; see engine note), sv10-41 Combusken, sv5-23 Rellor,
sv8pt5-21 Seaking, me2pt5-121 Koraidon ex, sv6pt5-6 Tapu Bulu, sv8pt5-78 Noctowl, sv7-114 Hoothoot, sv6-80 Abra,
sv6-112 Cornerstone Mask Ogerpon ex (encoding; see engine note), sv10-153 Team Rocket's Porygon, sv10-78 Zeraora,
me2pt5-87 Ralts, me2pt5-19 Team Rocket's Spidops, sv8-75 Smoochum, sv7-50 Joltik, sv10-22 Dolliv, me2pt5-110 Cynthia's Gabite,
sv8pt5-86 Regigigas, me2pt5-133 Cynthia's Spiritomb, sv9-96 N's Purrloin, sv6-118 Brute Bonnet, sv9-51 Tapu Koko ex,
me55-115 Ditto, me4-20 Froakie, me1-3 Mega Venusaur ex, sv8-21 Victini (encoding; see engine note), sv6-105 Conkeldurr,
sv10-128 Team Rocket's Sneasel, me5-59 Chi-Yu, me2-70 Empoleon ex, me1-31 Chi-Yu, sv8pt5-69 Duraludon, sv8-41 Feebas,
sv7-119 Bouffalant, sv5-74 Beheeyem (*), me4-56 Trubbish, me2pt5-289 Steven's Metagross ex,
me3-62 Meowth ex, me2pt5-76 Lillie's Clefairy ex, me2-14 Moltres, sv8-56 Chien-Pao, sv9-121 Dudunsparce ex, sv8pt5-10 Dipplin,
sv6pt5-40 Genesect, sv10-40 Torchic, sv6-17 Applin, me4-61 Metagross, sv10-134 Marnie's Impidimp, sv6-131 Tatsugiri,
me2pt5-33 N's Darmanitan, me4-70 Patrat, sv8pt5-158 Iron Crown ex (encoding; see engine note), me2pt5-106 Solrock,
me2pt5-127 Team Rocket's Honchkrow, me5-39 Dhelmise, sv5-69 Bronzong, me2pt5-18 Team Rocket's Tarountula, me55-72 Unown,
sv6-93 Enamorus, sv6pt5-2 Galvantula, me2pt5-109 Cynthia's Gible, sv8pt5-57 Okidogi, sv5-114 Metang, sv9-8 Maractus,
sv6-106 Greninja ex, sv8pt5-32 Iron Thorns ex, me5-68 Toucannon, me3-52 Drapion, me1-1 Bulbasaur, sv7-13 Dipplin,
sv10-34 Ethan's Typhlosion, rsv10pt5-55 Purrloin, me3-51 Skorupi, me2-61 Mega Sharpedo ex, zsv10pt5-6 Petilil, sv8pt5-50 Riolu,
sv8-151 Bouffalant, sv6pt5-50 Eevee, sv10-144 Steven's Metang, me4-32 Deoxys, me2pt5-172 Mega Audino ex.

(*) sv5-74 Beheeyem "20×, for each of your Pokémon in play": the encoding keeps the imported base 20 and adds
`PerBench 20`. Since the attacker is the Active, 20 + 20 × Bench = 20 × Pokémon in play, so it is correct, but only by
accident. A clearer form: `"damage": 0, [{"op":"PerInPlay","per":20,"filter":{}}]`.

Checked and fine (the less obvious ones):
- Metallic Hammer: `feasible()` declines Optional unless 3 matching Metal Energy are attached.
- Flamebody Cannon: `DiscardSelfEnergy 99` discards all with no choice.
- Trubbish: `OppEnergyDiscard` inside an attack targets the opponent's Active (slot 0).
- Hacking: the `XGe` guard is deferred to pass 1, after the discard.
- Bouffalant Curly Wall: `InPlayHas 2 Bouffalant` counts itself, and the per-name dedup gives "doesn't stack".
- Ethan's Typhlosion: Ethan's Adventure is the only Ethan's Supporter in Standard.

## Engine notes (outside the JSON; for the engine owners)

1. **Stronger than printed. Froslass Freezing Shroud ignores effect prevention.** `checkup()` adds 10×n damage directly
   to every Pokémon with an Ability. It does not check `counters_ok` / `fx_ok`, so it ignores Hide 'n' Sneak-style
   `PassivePreventEffects{Abilities}` / `PassivePreventEffectsAll` and Battle Cage `NoBenchCounters` on the opponent's
   Bench. Counters from an opponent's Ability should be blocked by these.
2. **Weaker than printed. Froslass does not stack.** `checkup()` takes `n = max(k)` per player. Each Froslass's Ability
   resolves on its own, so 2 Froslass = 2 counters each.
3. **Weaker than printed. PassiveBoost is deduplicated by Pokémon name** (`attack_damage`: "each ability name counts
   once"). That is right for "doesn't stack" text (Curly Wall uses PassiveReduceAll, which is fine), but Victini Victory Cheer
   and Iron Crown ex Cobalt Command have no such clause. 2 Victini should give +20, and 2 Iron Crown ex should give
   +40 to other Future Pokémon. Suggest an opt-in `no_stack` flag instead of a blanket dedup.
4. **Stronger than printed (edge case). `has_ability` filters read the printed card, not the live state.**
   - Cornerstone Mask Ogerpon ex (`PassiveImmune {has_ability:true}` via `dmg_shielded`) still blocks an attacker whose
     Ability is turned off (Iron Thorns ex Initialization, an Ability-blocking Stadium). That attacker "has no Abilities",
     so the damage should go through.
   - The same applies to Galvantula's `vs: {has_ability:true}`.
   - Fix: evaluate `has_ability` with `ability_off`.
5. Minor (AccelFromTop): if `open_slot` cannot open, the held Metal Energy is pushed to the discard rather than the
   bottom of the deck. This is unreachable in practice, since the ability's own Pokémon is always a legal recipient.
