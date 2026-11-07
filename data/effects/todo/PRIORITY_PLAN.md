# Priority plan: making the 81 priority cards exact

**Input.** `data/effects/todo/priority_cards.json`: 81 cards. 5 are played in tournament decks, and 76 are played competitively according to Limitless.

**Method.** Each card was read against two sources:
- its printed text, from `data/standard_cards.json`;
- its current encoding, from `data/effects/pokemon/*`, `trainers*` and `energy*`.

The language checked is EFFECTS.md plus `src/cards.rs` / `src/engine.rs` as of the Round 4 work in progress. These R4 ops are present: `FirstTurnAttack`, `OnToActive` / `OnToBench`, `MoveEnergy.one_target`, `Rest::ShuffleBottom`, `SelfHpLeftLe`, `DefenderVulnerableNext`, `OppTrainerCoinNext`, `PerBenchWithEnergy`. Feature syntax follows `data/effects/todo/FEATURES_R5.md`.

## Summary

| Verdict | Cards |
|---|---|
| (a) exact now with existing ops (R1–R4) | **5** |
| (b) exact after specific FEATURES_R5 features (sub-parts) | **76** |
| (c) truly blocked | **0** |

**(a) cards:** sv5-126 Hoothoot, sv10-3 Yanmega ex, me1-105 Delibird, sv6-9 Volbeat, me2-90 Grimsley's Move. Apply these now. Each is a data-only edit in the file named in its section.

### Gaps in FEATURES_R5

Three things the (b) cards need are **not** specified in FEATURES_R5. They are folded into the feature list below:
- **GAP-A**, `PassiveOppCost{delta, filter}`: Antique Root Fossil's Primal Root. F48 only gives Jaw Fossil's ability.
- **GAP-B**, card field `no_recover`: Neutralization Zone's "can't be put into your hand or deck from the discard pile". Without it, sv8-87 and rsv10pt5-76 can take the card back from the discard pile, which is stronger than printed.
- **F33.until**, `OppHandRandom{until: 5}`: Furfrou's Hand Trim.

### Spec corrections

- **Energy counts.** F31 `energy_le` / `energy_ge` must count **Energy units provided** (like `SelfEnergyGe`), not Energy cards. "2 or less Energy attached" (Bastiodon, Walrein) counts a 2-unit card as 2, but the F31 table says "Energy cards".
- **Cost scalers.** F32 `CostLess.per: Count` reduces the cost by **n × count**. The existing `per: "OppPrizesTaken"` adds n + count; keep that for Blood Moon and document the difference.
- **Prize passives on a KO'd Pokémon.** F40 must read the KO'd Pokémon's `PassivePrize`, with its `Require`s (e.g. Munkidori's Pecharunt ex check), **before** `remove_from_play`.
- **Yanmega ex.** FEATURES_R5 lists sv10-3 under F43 / F51, but R4 already covers it (`OnToActive` + `MoveEnergy.one_target`). Drop it there.
- **Hand reveals.** Information-only hand reveals (Hoothoot, Whimsicott ex, Mr. Mime) can use the existing `Search{from: "OppHand", n: 0}`: `open_pick` marks the whole hand known and returns. `RevealOppHand` isn't needed for these cards.
- **`data/effects/stronger.json`.** Remove sv10-3 now, sv8-28 after F34, and sv5-38 after F42.

## Minimal feature set, in implementation order

This is meant for one focused round right after R4 merges.
- Each step lists only the **sub-parts** that the 81 cards need.
- The package column says which package the step belongs to, so that when P1–P5 later run in parallel, each package skips what is already done.
- Steps 0–3 come first: 32 cards need at least one of them, and 22 cards are finished by them alone. After that the order is by cards unblocked per effort.
- Steps 4–22 are independent of each other, with two exceptions: step 3's `DamageTakenLastTurn` reads step 8's field, and step 15's `PrizeHandSwap` reuses step 7's helper.

A card is fully exact once all of its steps are in.

| # | Step | Pkg | Sub-parts | Cards unblocked |
|---|---|---|---|---|
| 0 | P0 prerequisites (subset) | P0 | `S0.xfilter`, `S0.count` | 0: infrastructure for steps 2–3 |
| 1 | F41 attached-card effect lists | P0 | `F41` | 3: Magnetic Metal Energy (me4-85), Voltaic Lightning Energy (me5-84), Shadowy Darkness Energy (me5-83) |
| 2 | F31 subset: filters + 2 conds | P1 | `F31.cond`, `F31.status`, `F31.damaged`, `F31.has_card`, `F31.has_energy`, `F31.energy`, `F31.retreat`, `F31.evolved`, `F31.not_owner`, `F31.name_in_play` | 14: Okidogi ex (sv6pt5-36), Bastiodon (mep-85), Gholdengo (sv8-131), Walrein (sv8-45), Heavy Baton (sv5-151), Haxorus (sv6pt5-46), Archaludon (sv8pt5-70), Team Rocket's Arbok (sv10-113), Love Ball (sv6-156), Hisuian Arcanine (sv6-100), Walking Wake ex (sv8pt5-178), Yveltal (sv6pt5-35), Amoonguss (zsv10pt5-11), Mega Darkrai ex (me5-48) |
| 3 | F32 subset: counts, Cmp, cost scalers | P1 | `F32.core`, `F32.energy`, `F32.retreat`, `F32.cost`, `GAP-A` | 15: Slither Wing (sv6pt5-26), Alolan Exeggutor (me55-2), Iron Boulder (sv8pt5-46), Crabominable (sv7-42), Sandy Shocks (sv5-98), Mega Chandelure ex (me5-38), Slaking ex (sv8-147), Sylveon ex (me55-71), Antique Root Fossil (sv7-130), Diancie (sv7-86), Decidueye ex (me3-12), Whimsicott ex (rsv10pt5-5), Cinccino (sv5-137), Mega Heracross ex (me2-4), Incineroar ex (sv5-34) |
| 4 | F44 retreat modifiers | P3 | `F44.passive`, `F44.tool` | 6: Mega Chandelure ex (me5-38), Ethan's Magcargo (me2pt5-24), Charmander (me2-11), Magnetic Metal Energy (me4-85), Archaludon (sv8pt5-70), Rescue Board (sv8pt5-126) |
| 5 | F42 subset: locks without `Delayed` | P3 | `F42.supporter_lock`, `F42.no_retreat`, `F42.atk_lock`, `F42.until_leaves`, `F42.no_heal` | 5: Scream Tail ex (sv6-94), Slakoth (sv8-145), Walrein (sv8-45), Gouging Fire ex (sv5-38), Yveltal (me55-100) |
| 6 | F40 subset + `no_stack` | P4 (+ P2-bugs 1 flag) | `F40.prize`, `F40.take`, `F40.win`, `P2.no_stack` | 6: Munkidori ex (sv6pt5-37), Lt. Surge's Bargain (me1-120), N's Sigilyph (sv9-64), Umbreon ex (sv8pt5-60), Mega Gengar ex (me2pt5-125), Togekiss (me2pt5-82) |
| 7 | F33 random opponent hand cards (+ `until`) | P4 | `F33`, `F33.until` | 4: Snorunt (sv6-51), Furfrou (me3-67), Espeon ex (sv8pt5-34), Team Rocket's Chingling (sv10-85) |
| 8 | F37 subset: damage memory + Tool KO trigger | P2 | `F37.memory`, `F37.tool_ko` | 2: Heavy Baton (sv5-151), Mega Heracross ex (me2-4) |
| 9 | F36 subset: damage modifiers | P2 | `F36.stadium_reduce`, `F36.reduce_all`, `F36.ignore_effects`, `F36.boost_this_turn`, `F36.types`, `F36.tool_shield` | 7: Bastiodon (mep-85), Neutralization Zone (sv6pt5-60), Full Metal Lab (sv5-148), Shadowy Darkness Energy (me5-83), Walking Wake ex (sv8pt5-178), Feraligatr (sv5-41), Iron Treads (sv5-118) |
| 10 | F34 subset: own-side damage | P2 | `F34.own`, `F34.own_rule` | 4: Neutralization Zone (sv6pt5-60), Full Metal Lab (sv5-148), Centiskorch (sv8-28), Girafarig (sv6-83) |
| 11 | F38 subset: `CheckupExtra` | P2 | `F38.extra` | 2: Perilous Jungle (sv5-156), Magmortar (sv9-21) |
| 12 | F35 subset: `PlaceCounters.targets` | P2 | `F35.targets` | 1: Team Rocket's Crobat ex (sv10-122) |
| 13 | F39 subset | P4 | `F39.ko_choose`, `F39.self_to_hand` | 2: Team Rocket's Crobat ex (sv10-122), Alolan Exeggutor ex (sv8-133) |
| 14 | F46 subset | P4 | `F46.optional`, `F46.by_opp`, `F46.opp_top`, `F46.use_trainer` | 4: Lt. Surge's Bargain (me1-120), Meddling Memo (sv8-181), Accompanying Flute (sv6-142), Mr. Mime (sv5-63) |
| 15 | F49 subset | P4 | `F49.prize_up`, `F49.prize_hand_swap`, `F49.hand_top`, `F49.keep`, `F49.no_return` | 5: Cresselia (sv6pt5-21), Morpeko (sv6-72), Team Rocket's Bother-Bot (sv10-172), Gumshoos (me1-110), Milotic (sv6-50) |
| 16 | GAP-B: `no_recover` card field | P4 | `GAP-B` | 1: Neutralization Zone (sv6pt5-60) |
| 17 | F47 subset | P3 | `F47.first_turn`, `F47.setup` | 2: Meloetta ex (zsv10pt5-44), Cinderace (me1-28) |
| 18 | F48 Antique Fossils | P5 | `F48` | 3: Antique Root Fossil (sv7-130), Fossil Quarry (me5-76), Antique Armor Fossil (me5-72) |
| 19 | F51 subset | P5 | `F51.attach_tool`, `F51.each_target` | 2: Reboot Pod (sv5-158), Farfetch'd (sv6-132) |
| 20 | F45 subset | P5 | `F45.heal_choose` | 1: Scream Tail (sv5-77) |
| 21 | F52 subset | P5 | `F52.bench_lock` | 1: Gastrodon (sv8-107) |
| 22 | F53 coin re-flip | P2 | `F53` | 1: Backtrack Badge (me5-74) |

### What each step implements

**0. P0 prerequisites (subset)** (P0)

- `SRef` / `XFilter` + `CardFilter.x`, and `Game.fx_self`.
- The mechanical conversion of slot-context filter call sites to `pmatch` / `pmatch_attacker`. Every F31 in-play field below needs it: `BenchHas`, `CountersEach.filter`, `PassiveRetreat.filter`, `AttackLockNext.filter`, `PassiveReduceAll.attacker`.
- `enum Count` + `count()` with `Const` / `X`, and `Cond::{Cmp, SelfMatch, OppActiveMatch}` declared.
- Skip F30, which no card below needs. F55 is still worth doing, but no card depends on it.

**1. F41 attached-card effect lists** (P0)

`attached_effects(slot)` = the Tool's effects + each attached Energy card's `effects`, gated by `holder` and `feat.energy_effects`.

**2. F31 subset: filters + 2 conds** (P1)

- Conds `SelfMatch`, `OppActiveMatch`.
- In-play fields: `status` (`[]` = any), `damaged`, `has_card`, `has_energy`, `energy_le` (**Energy units**, see Bastiodon), `retreat`, `evolved_this_turn`.
- Card fields: `not_owner` (it can live in `CardFilter` directly), `name_in_play: Opp`.
- Skip: `counters*`, `hp_left_*` (R4's `SelfHpLeftLe` covers Rescue Board), `position`, `resistance`, `attack`, `type_attached`.

**3. F32 subset: counts, Cmp, cost scalers** (P1)

- Count kinds: `Hand{side, filter}`, `Discard{filter}`, `Bench{side}`, `InPlay{side, filter}`, `EnergyCards{side, where: Self|All, card}`, `EnergyUnits{side, where: Self|All, etype}`, `EnergyTypes{side, where: All, basic_only}`, `Retreat{side Opp, where Active}`, and `DamageTakenLastTurn` (it reads step 8's field, so land it with step 8).
- Op `CountX`, cond `Cmp`.
- `CostLess.per: Count` (n × count), and `n >= 99` applied last.
- **GAP-A**: `PassiveOppCost{delta, filter}` in `attack_cost_of`.
- Bots: `max_x` / `attack_estimate` evaluate `CountX`.
- Skip: `Deck`, `Prizes`, `Tools`, `Statuses`, `HpLeft`, `Counters`, `CoinCount{flips: Count}`, `MillOpp.per_x`, `PassiveBoost.per`.

**4. F44 retreat modifiers** (P3)

- `PassiveRetreat{set | delta, side, where, filter, self_only}` and `ToolRetreat{set, cond}` (also on Energy through F41), in FEATURES_R5's `retreat_cost_of` order.
- Skip: `PassiveRetreatCoin`, `bench_only`.

**5. F42 subset: locks without `Delayed`** (P3)

- `OppSupporterLock`, `SelfNoRetreatNext`, `AttackLockNext{side: Opp, filter}`, `LockThisAttackNext{until_leaves_active}`, and the passive `PassiveNoHeal{where: OppActive}`.
- **None of the 81 cards needs `Delayed` / `DefenderLock` / `OppTrainerCoin`**: leave the trigger-record machinery (`delayed[3]`, `Resume.end`) to P3.

**6. F40 subset + `no_stack`** (P4 (+ P2-bugs 1 flag))

- `PassivePrize{delta | set, side, ko, by, by_attack, self_only, where, coin}` in `process_kos`. Read the KO'd Pokémon's passive before it is removed.
- `TakePrizes{n, both}` (+ the win / draw check) and `WinGame`.
- `AbilityDef.no_stack`: the parse + the dedupe in `process_kos`. The P2 `attack_damage` stacking change can wait for P2.

**7. F33 random opponent hand cards (+ `until`)** (P4)

`OppHandRandom{n | until, dest: Discard|Deck, reveal}`. Expose a helper `random_hand_card(o)` for F49's `PrizeHandSwap`.

**8. F37 subset: damage memory + Tool KO trigger** (P2)

- Slot `dm_taken_turn`, `dm_taken`, set in `deal_attack_damage` and read by `Count DamageTakenLastTurn`.
- Tool `on_damaged` honours the card field `ko_only`.
- Skip: `RetaliateNext.equal`, `DiscardSource`, `watch`, `DamageAttacker.per_x`, `pend_amt`.

**9. F36 subset: damage modifiers** (P2)

- `StadiumReduce{amount | prevent, filter, attacker}`.
- `PassiveReduceAll{prevent, attacker, bench_only}`.
- `PassiveIgnoreEffects`.
- `BoostThisTurn` (slot `dm_boost_*`, this Pokémon only).
- `PassiveTypes` (`ptypes()` for W/R and type filters).
- `ToolShield{damage, where: Bench}`.
- Skip: `PassivePreventIfGe`, `PassiveWeakenOpp`, `PassiveWeaknessMult`, `PassiveHpAll`, `DefenderWeakness`, `BoostNext`, `DefenderVulnerable` (R4 already has `DefenderVulnerableNext`), team `Shield`.

**10. F34 subset: own-side damage** (P2)

- `SpreadBench.side: Own`, and `Snipe.side: Own` (the attacker's `PickSlot`, sides 1).
- The pipeline rule: damage from my attack to my own Pokémon skips W/R, boosts and every "from the opponent's" reduction / prevention (`from_opp` default true). The Tera Bench rule still applies.
- Skip: `DamageEach`.

**11. F38 subset: `CheckupExtra`** (P2)

- Passive and Stadium `CheckupExtra{status, n, side, filter, active_only}`. Ability extras go through `counters_ok(fx::ABILITY)`, one placement per copy.
- Skip: `poison_n` / `Status.counters`, `OnCheckup`, `StatusChoose`. The Froslass fix is recommended but no card here needs it.

**12. F35 subset: `PlaceCounters.targets`** (P2)

k distinct picks (min(k, legal targets)), then n counters on each. Skip `per_x` and `CountersToHp`.

**13. F39 subset** (P4)

- `KnockOut{where: Choose, side: Opp, filter, bench_only}`: an effect (fx-checked), not damage.
- `SelfToHand{discard_attached}`.
- Skip: `Each`, `LeastHp`, `Attacker`, `DiscardFromPlay`, `SelfToDeck`, `PassiveKoTo`.

**14. F46 subset** (P4)

- `Optional{who: Opp, else}`.
- `ByOpp{n}` (needs `Resume.end`).
- Search `from: OppTop` (dest = the zone owner's Bench), plus F56 (2) for that window.
- `UseTrainer{from: OppHand, filter, optional}`.
- Skip: `from: OppDiscard / OppDeck`, `all`, the Bottom-`rest` fix, `UseTrainer{MillTop}`.

**15. F49 subset** (P4)

- Player `prize_up` (`determinize` keeps face-up Prizes; `public_cards` includes them).
- `PrizeFaceUp{optional}` (listed in `sets_x`), `PrizeHandSwap`, `HandTopSwap`, `Rest::Keep`.
- The passive `PassiveNoReturnToHand{side}`, checked in `remove_from_play(to_hand)` / `ToHand` / `SelfToHand`.
- Skip: `RevealOppHand` (the existing `Search{OppHand, n: 0}` does it), `PeekOppTop`, `LookPrize`.

**16. GAP-B: `no_recover` card field** (P4)

Picks from the discard pile to Hand / Deck / Top / Bottom reject a card with `no_recover` (`has_candidate` / `pick_ok`). It is one boolean on CardDef.

**17. F47 subset** (P3)

- Passive `PassiveFirstTurnAttack`: it extends R4's `turn == 1` branch of `legal_attacks` to all attacks.
- Card field `setup_active_any_stage`: `SetupActive(h)`, with no mulligan change.
- Skip: Tool attacks, Ange Floette.

**18. F48 Antique Fossils** (P5)

The twin CardDef, `PlayBasic` of `play_as` Items, `DiscardFossil`, and `Search{dest: Bench}` of a `play_as` Item. Primal Root also needs GAP-A (step 3).

**19. F51 subset** (P5)

`Attach` of Tool cards (to a recipient without a Tool) and `Attach.each_target`. Skip the `on_attach` rule fix (no card here needs it). R4 already has `MoveEnergy.one_target`.

**20. F45 subset** (P5)

`Heal{target: Choose, where: Bench, filter}`. Skip the `HealAll` v2 fields and `SelAll`.

**21. F52 subset** (P5)

`PassiveAbilityLock{where: Bench, bench_holder}` in `ability_off`. Skip Item / Supporter prevention, `ToolStatusImmune`, boomerang to Hand, `tool2`.

**22. F53 coin re-flip** (P2)

`ToolReflip{once_per_turn}` (pass-0 coins).

### Hand-off to the later parallel packages

Each package can skip the steps done in this round:
- **P0**: steps 0 (S0.xfilter, S0.count); 1 (F41).
- **P1**: steps 2 (F31.cond, F31.status, F31.damaged, F31.has_card, F31.has_energy, F31.energy, F31.retreat, F31.evolved, F31.not_owner, F31.name_in_play); 3 (F32.core, F32.energy, F32.retreat, F32.cost, GAP-A).
- **P2**: steps 8 (F37.memory, F37.tool_ko); 9 (F36.stadium_reduce, F36.reduce_all, F36.ignore_effects, F36.boost_this_turn, F36.types, F36.tool_shield); 10 (F34.own, F34.own_rule); 11 (F38.extra); 12 (F35.targets); 22 (F53).
- **P3**: steps 4 (F44.passive, F44.tool); 5 (F42.supporter_lock, F42.no_retreat, F42.atk_lock, F42.until_leaves, F42.no_heal); 17 (F47.first_turn, F47.setup).
- **P4**: steps 6 (F40.prize, F40.take, F40.win, P2.no_stack); 7 (F33, F33.until); 13 (F39.ko_choose, F39.self_to_hand); 14 (F46.optional, F46.by_opp, F46.opp_top, F46.use_trainer); 15 (F49.prize_up, F49.prize_hand_swap, F49.hand_top, F49.keep, F49.no_return); 16 (GAP-B).
- **P5**: steps 18 (F48); 19 (F51.attach_tool, F51.each_target); 20 (F45.heal_choose); 21 (F52.bench_lock).

Everything else in each package's FEATURES_R5 section is still to do, including F30, F55, `Delayed`, F43, `DamageEach`, `CountersToHp`, `RevealOppHand` / `PeekOppTop`, and F50.

## Cards

Each card lists its printed text, its verdict, the features it needs (if any), the file to edit, and the replacement JSON.

### 1. sv6-51 Snorunt (tournament, decks: 8)

Printed:
- **Astonish** [WC] 20: Choose a random card from your opponent's hand. Your opponent reveals that card and shuffles it into their deck.

- Verdict: **(b) needs R5**
- Needs: `F33`
- File: `data/effects/pokemon/new6.json`

```json
{"sv6-51": {
  "attacks": {
    "Astonish": {"effects": [{"op": "OppHandRandom", "n": 1, "dest": "Deck", "reveal": true}]}
  }
}}
```

### 2. sv5-126 Hoothoot (tournament, decks: 4)

Printed:
- **Silent Wing** [CC] 20: Your opponent reveals their hand.

- Verdict: **(a) exact now**
- File: `data/effects/pokemon/new1.json`

```json
{"sv5-126": {
  "attacks": {
    "Silent Wing": {"effects": [{"op": "Search", "from": "OppHand", "n": 0}]}
  }
}}
```

This works today: `Search{from: OppHand}` reveals the whole hand in `open_pick` (`known_hand`), and `n: 0` returns at once without a pick. The attack is information only, so this is exact. After F49 lands, `RevealOppHand` is the clean spelling.

### 3. sv6pt5-26 Slither Wing (tournament, decks: 4)

Printed:
- **Iron Smasher** [FC] 20+: If your opponent has any Future Pokémon in play, this attack does 120 more damage.
- **Smashing Wing** [FFC] 130: Discard 2 Energy from this Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F32.core`
- File: `data/effects/pokemon/new2.json`

```json
{"sv6pt5-26": {
  "attacks": {
    "Iron Smasher": {"effects": [{"op": "SkipUnless", "cond": {"c": "Cmp", "a": {"k": "InPlay", "side": "Opp", "filter": {"future": true}}, "op": "Ge", "b": 1}, "n": 1}, {"op": "BonusDamage", "amount": 120}]},
    "Smashing Wing": {"effects": [{"op": "DiscardEnergy", "who": "Self", "n": 2}]}
  }
}}
```

### 4. sv6pt5-36 Okidogi ex (tournament, decks: 1)

Printed:
- **Poisonous Musculature** [C] : Search your deck for up to 2 Basic Darkness Energy cards and attach them to this Pokémon. Then, shuffle your deck. If you attached Energy to a Pokémon in this way, this Pokémon is now Poisoned.
- **Chain-Crazed** [DDC] 130+: If this Pokémon is Poisoned, this attack does 130 more damage.

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.status`
- File: `data/effects/pokemon/new1.json`

```json
{"sv6pt5-36": {
  "attacks": {
    "Poisonous Musculature": {"effects": [{"op": "Search", "n": 2, "filter": {"kind": "BasicEnergy", "type": "Darkness"}, "dest": "Attach", "to": {"where": "Self"}}, {"op": "SkipUnless", "cond": {"c": "XGe", "n": 1}, "n": 1}, {"op": "SelfStatus", "status": "Poisoned"}]},
    "Chain-Crazed": {"effects": [{"op": "SkipUnless", "cond": {"c": "SelfMatch", "filter": {"status": ["Poisoned"]}}, "n": 1}, {"op": "BonusDamage", "amount": 130}]}
  }
}}
```

### 5. sv10-3 Yanmega ex (tournament, decks: 1)

Printed:
- Ability **Buzzing Boost**: Once during your turn, when this Pokémon moves from your Bench to the Active Spot, you may search your deck for up to 3 Basic Grass Energy cards and attach them to this Pokémon. Then, shuffle your deck.
- **Jet Cyclone** [GGGC] 210: Move 3 Energy from this Pokémon to 1 of your Benched Pokémon.

- Verdict: **(a) exact now**
- File: `data/effects/pokemon/new10.json (it wins over new4.json under the F55 precedence rule; delete the new4 entry or make it identical)`

```json
{"sv10-3": {
  "ability": {"trigger": "OnToActive", "optional": true, "effects": [{"op": "Search", "n": 3, "filter": {"kind": "BasicEnergy", "type": "Grass"}, "dest": "Attach", "to": {"where": "Self"}}]},
  "attacks": {
    "Jet Cyclone": {"effects": [{"op": "MoveEnergy", "from": "Self", "to": "OwnBench", "n": 3, "one_target": true}]}
  }
}}
```

Both pieces are Round 4:
- trigger `OnToActive`: in `step`, gated by `feat.to_bench`, once per turn through `ability_turn`. `optional` defaults to false for this trigger, so it must be set;
- `MoveEnergy.one_target`: `slot_ok` step 3 keeps every unit on the first recipient.

FEATURES_R5 still lists Yanmega under F43 / F51, so skip it there. Also remove `sv10-3` from `data/effects/stronger.json`.

### 6. me1-105 Delibird (Limitless, decks: 0)

Printed:
- **Quick Gift** [C] : If you go first, you can use this attack during your first turn. Search your deck for a card and put it into your hand. Then, shuffle your deck.
- **Gentle Slap** [CC] 30

- Verdict: **(a) exact now**
- File: `data/effects/pokemon/new1.json`

```json
{"me1-105": {
  "attacks": {
    "Quick Gift": {"effects": [{"op": "FirstTurnAttack"}, {"op": "Search", "n": 1, "filter": {}, "min": 1}]}
  }
}}
```

The R4 marker `FirstTurnAttack` (`legal_attacks`, `turn == 1`: the first player's first turn) is exactly "If you go first, you can use this attack during your first turn". A search for "a card" has no qualifier, so it can't fail while the deck has cards (`min: 1`).

### 7. me55-2 Alolan Exeggutor (Limitless, decks: 0)

Printed:
- Ability **Scale Up**: If this Pokémon has 6 or more Grass Energy attached, it gets +250 HP.
- **Mega Drain** [GCCC] 150: Heal 50 damage from this Pokémon

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.energy`
- File: `data/effects/pokemon/new3.json`

```json
{"me55-2": {
  "ability": {"trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "Cmp", "a": {"k": "EnergyUnits", "where": "Self", "etype": "Grass"}, "op": "Ge", "b": 6}}, {"op": "PassiveHp", "amount": 250}]},
  "attacks": {
    "Mega Drain": {"effects": [{"op": "HealSelf", "amount": 50}]}
  }
}}
```

### 8. sv8pt5-46 Iron Boulder (Limitless, decks: 0)

Printed:
- **Adjusted Horn** [PC] 170: If you don't have the same number of cards in your hand as your opponent, this attack does nothing.

- Verdict: **(b) needs R5**
- Needs: `F32.core`
- File: `data/effects/pokemon/new5.json`

```json
{"sv8pt5-46": {
  "attacks": {
    "Adjusted Horn": {"effects": [{"op": "FailUnless", "cond": {"c": "Cmp", "a": {"k": "Hand"}, "op": "Eq", "b": {"k": "Hand", "side": "Opp"}}}]}
  }
}}
```

Drop the `"damage": 0` override; the printed 170 is imported.

### 9. sv6pt5-37 Munkidori ex (Limitless, decks: 0)

Printed:
- Ability **Oh No You Don't**: If this Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon, and if you have any Pecharunt ex in play, your opponent takes 1 fewer Prize card.
- **Dirty Headbutt** [DDC] 190: During your next turn, this Pokémon can't use Dirty Headbutt.

- Verdict: **(b) needs R5**
- Needs: `F40.prize`
- File: `data/effects/pokemon/new1.json`

```json
{"sv6pt5-37": {
  "ability": {"trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "InPlayHas", "n": 1, "filter": {"name": "Pecharunt ex"}}}, {"op": "PassivePrize", "delta": -1, "self_only": true, "by_attack": true}]},
  "attacks": {
    "Dirty Headbutt": {"effects": [{"op": "LockThisAttackNext"}]}
  }
}}
```

`process_kos` must read the KO'd Pokémon's passive (and its `Require`s) **before** it is removed from play.

### 10. sv7-42 Crabominable (Limitless, decks: 0)

Printed:
- Ability **Food Prep**: Attacks used by this Pokémon cost Colorless less for each Kofu card in your discard pile.
- **Haymaker** [WCCCC] 250: During your next turn, this Pokémon can't use Haymaker.

- Verdict: **(b) needs R5**
- Needs: `F32.cost`
- File: `data/effects/pokemon/new5.json`

```json
{"sv7-42": {
  "ability": {"trigger": "Passive", "effects": [{"op": "CostLess", "n": 1, "per": {"k": "Discard", "filter": {"name": "Kofu"}}}]},
  "attacks": {
    "Haymaker": {"effects": [{"op": "LockThisAttackNext"}]}
  }
}}
```

Spec point: with a Count `per`, the reduction is `n × count` (FEATURES_R5's Incineroar example uses `n: 1`). The existing `per: "OppPrizesTaken"` adds `n + count` in `attack_cost_of`; keep that for Blood Moon and document the difference.

### 11. sv6-94 Scream Tail ex (Limitless, decks: 0)

Printed:
- **Scream** [C] : You can use this attack only if you go second, and only during your first turn. Your opponent can't play any Supporter cards from their hand during their next turn.
- **Crunch** [PCC] 120: Discard an Energy from your opponent's Active Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F42.supporter_lock`
- File: `data/effects/pokemon/new5.json`

```json
{"sv6-94": {
  "attacks": {
    "Scream": {"effects": [{"op": "Require", "cond": {"c": "MyFirstTurn"}}, {"op": "RequireNot", "cond": {"c": "WentFirst"}}, {"op": "OppSupporterLock"}]},
    "Crunch": {"effects": [{"op": "DiscardEnergy", "who": "OppActive", "n": 1}]}
  }
}}
```

### 12. sv8-107 Gastrodon (Limitless, decks: 0)

Printed:
- Ability **Sticky Bind**: As long as this Pokémon is on your Bench, Benched Stage 2 Pokémon (both yours and your opponent's) have no Abilities.
- **Mud Shot** [FCC] 80

- Verdict: **(b) needs R5**
- Needs: `F52.bench_lock`
- File: `data/effects/pokemon/new2.json`

```json
{"sv8-107": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveAbilityLock", "side": "Both", "where": "Bench", "bench_holder": true, "filter": {"stage": 2}}]}
}}
```

### 13. mep-85 Bastiodon (Limitless, decks: 0)

Printed:
- Ability **Ancient Bulwark**: As long as this Pokémon is on your Bench, prevent all damage done to each of your Pokémon by attacks from your opponent's Pokémon that have 2 or less Energy attached.
- **Hammer In** [MMC] 160

- Verdict: **(b) needs R5**
- Needs: `F36.reduce_all`, `F31.energy`
- File: `data/effects/pokemon/new5.json`

```json
{"mep-85": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveReduceAll", "amount": 0, "prevent": true, "filter": {}, "attacker": {"energy_le": 2}, "bench_only": true}]}
}}
```

`attacker` is read through `pmatch_attacker`. **`energy_le` must count Energy provided** (units, like `SelfEnergyGe` / `etotal`), not Energy cards: "2 or less Energy attached" counts a 2-unit Special Energy as 2. FEATURES_R5's F31 table says "Energy cards"; fix the table, or add `energy_units_le`.

### 14. me1-120 Lt. Surge's Bargain (Limitless, decks: 0)

Printed:
- Ask your opponent if each player may take a Prize card. If yes, each player takes a Prize card. If no, you draw 4 cards.

- Verdict: **(b) needs R5**
- Needs: `F46.optional`, `F40.take`
- File: `data/effects/trainers/new6.json`

```json
{"Lt. Surge's Bargain": {
  "effects": [{"op": "Optional", "who": "Opp", "n": 1, "else": 1}, {"op": "TakePrizes", "n": 1, "both": true}, {"op": "Draw", "n": 4}]
}}
```

The choice is the opponent's.
- Yes: each player takes a Prize (the current player first; both at 0 is a draw), and the Draw is skipped.
- No: only the Draw.

### 15. sv6pt5-21 Cresselia (Limitless, decks: 0)

Printed:
- **Healing Pirouette** [P] : Heal 20 damage from each of your Pokémon.
- **Crescent Purge** [PPP] 80+: You may turn 1 of your face-down Prize cards face up. If you do, this attack does 80 more damage. (That Prize card remains face up for the rest of the game.)

- Verdict: **(b) needs R5**
- Needs: `F49.prize_up`
- File: `data/effects/pokemon/new5.json`

```json
{"sv6pt5-21": {
  "attacks": {
    "Healing Pirouette": {"effects": [{"op": "HealAll", "amount": 20}]},
    "Crescent Purge": {"effects": [{"op": "PrizeFaceUp", "optional": true}, {"op": "PerX", "per": 80}]}
  }
}}
```

`PrizeFaceUp` sets X = 1 if a Prize was turned face up, so it must be listed in `Effect::sets_x()`. The loader then runs it in pass 0 before the `PerX` (the existing "X-producer before PerX" rule), and its Yes/No pauses pass 0. This avoids the pass-order question of `SkipUnless XGe` + `BonusDamage`.

### 16. sv5-98 Sandy Shocks (Limitless, decks: 0)

Printed:
- **Magnetic Burst** [F] 20+: If you have 3 or more Energy in play, this attack does 70 more damage. This attack's damage isn't affected by Weakness.
- **Power Gem** [FC] 60

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.energy`
- File: `data/effects/pokemon/new2.json`

```json
{"sv5-98": {
  "attacks": {
    "Magnetic Burst": {"effects": [{"op": "SkipUnless", "cond": {"c": "Cmp", "a": {"k": "EnergyUnits", "where": "All"}, "op": "Ge", "b": 3}, "n": 1}, {"op": "BonusDamage", "amount": 70}, {"op": "NoWeakness"}]}
  }
}}
```

"3 or more Energy in play" counts the units provided on all my Pokémon (`EnergyUnits`, side Me, where All).

### 17. sv9-64 N's Sigilyph (Limitless, decks: 0)

Printed:
- **Psychic Sphere** [P] 20
- **Victory Symbol** [PCC] : If you use this attack when you have exactly 1 Prize card remaining, you win this game.

- Verdict: **(b) needs R5**
- Needs: `F40.win`
- File: `data/effects/pokemon/new5.json`

```json
{"sv9-64": {
  "attacks": {
    "Victory Symbol": {"effects": [{"op": "SkipUnless", "cond": {"c": "MyPrizesEq", "n": 1}, "n": 1}, {"op": "WinGame"}]}
  }
}}
```

### 18. sv6pt5-60 Neutralization Zone (Limitless, decks: 0)

Printed:
- Prevent all damage done to Pokémon that don't have a Rule Box (both yours and your opponent's) by attacks from the opponent's Pokémon ex and Pokémon V. (Pokémon ex, Pokémon V, etc. have Rule Boxes.) This card can't be put into your hand or deck from the discard pile.

- Verdict: **(b) needs R5**
- Needs: `F36.stadium_reduce`, `F34.own_rule`, `GAP-B`
- File: `data/effects/trainers/new6.json`

```json
{"Neutralization Zone": {
  "effects": [{"op": "StadiumReduce", "prevent": true, "filter": {"rule_box": false}, "attacker": {"ex": true}}],
  "no_recover": true
}}
```

The second paragraph, "This card can't be put into your hand or deck from the discard pile", is **not in FEATURES_R5**, and it matters. sv8-87 (`Search{from: Discard, filter: {kind: Trainer}}`) and rsv10pt5-76 (`Search{from: Discard}`, any card) could otherwise take it back, which is stronger than printed.

GAP-B adds a card field `no_recover`: `open_pick` / `has_candidate` reject such a card when the zone is the discard pile and the dest is Hand / Deck / Top / Bottom.

Other points:
- There are no Pokémon V in Standard H/I/J, so `{ex: true}` is the whole attacker filter.
- "From the opponent's Pokémon" is F34's `from_opp` rule: damage from my own attacks to my own Pokémon is not prevented.

### 19. me5-38 Mega Chandelure ex (Limitless, decks: 0)

Printed:
- Ability **Binding Flame**: Your opponent's Active Pokémon's Retreat Cost is Colorless more.
- **Phantom Maze** [PP] 130+: This attack does 50 more damage for each Colorless in your opponent's Active Pokémon's Retreat Cost.

- Verdict: **(b) needs R5**
- Needs: `F44.passive`, `F32.retreat`
- File: `data/effects/pokemon/new5.json`

```json
{"me5-38": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveRetreat", "delta": 1, "side": "Opp", "where": "Active"}]},
  "attacks": {
    "Phantom Maze": {"effects": [{"op": "CountX", "count": {"k": "Retreat", "side": "Opp", "where": "Active"}}, {"op": "PerX", "per": 50}]}
  }
}}
```

`Count Retreat` reads `retreat_cost_of`, so Binding Flame's +1 is counted. "Each Colorless in your opponent's Active Pokémon's Retreat Cost" means the current cost.

### 20. zsv10pt5-44 Meloetta ex (Limitless, decks: 0)

Printed:
- Ability **Debut Performance**: If you go first, this Pokémon can use attacks during your first turn.
- **Echoed Voice** [P] 30: During your next turn, this Pokémon's Echoed Voice attack does 80 more damage (before applying Weakness and Resistance).

- Verdict: **(b) needs R5**
- Needs: `F47.first_turn`
- File: `data/effects/pokemon/new5.json`

```json
{"zsv10pt5-44": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveFirstTurnAttack"}]},
  "attacks": {
    "Echoed Voice": {"effects": [{"op": "SkipUnless", "cond": {"c": "UsedAttackLastTurn", "name": "Echoed Voice"}, "n": 1}, {"op": "BonusDamage", "amount": 80}]}
  }
}}
```

Implementation: in `legal_attacks`' R4 `turn == 1` branch, offer every attack (not only `FirstTurnAttack` ones) when the Active has a working `PassiveFirstTurnAttack`. Putting `FirstTurnAttack` on Echoed Voice instead would be stronger under an Ability lock (e.g. Iron Thorns ex, since Meloetta ex has a Rule Box).

### 21. sv6-72 Morpeko (Limitless, decks: 0)

Printed:
- Ability **Snack Seek**: Once during your turn, you may look at the top card of your deck. You may discard that card.
- **Pick and Stick** [L] : Attach up to 2 Basic Energy cards from your discard pile to your Pokémon in any way you like.

- Verdict: **(b) needs R5**
- Needs: `F49.keep`
- File: `data/effects/pokemon/new4.json`

```json
{"sv6-72": {
  "ability": {"trigger": "Activated", "effects": [{"op": "Require", "cond": {"c": "MyDeckGe", "n": 1}}, {"op": "Search", "n": 1, "from": "Top", "look": 1, "dest": "Discard", "rest": "Keep"}]},
  "attacks": {
    "Pick and Stick": {"effects": [{"op": "Attach", "from": "Discard", "n": 2, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Any"}}]}
  }
}}
```

`Rest::Keep`: a card that is not taken stays on top, and its owner knows it (`known_top = max(known_top, 1)`).

### 22. me5-74 Backtrack Badge (Limitless, decks: 0)

Printed:
- Once during your turn, after you flip any coins for an attack of the Colorless Pokémon this card is attached to, you may ignore all results of those coin flips and begin flipping those coins again.

- Verdict: **(b) needs R5**
- Needs: `F53`
- File: `data/effects/trainers/new6.json`

```json
{"Backtrack Badge": {
  "holder": {"type": "Colorless"},
  "effects": [{"op": "ToolReflip", "once_per_turn": true}]
}}
```

F53 covers pass-0 coins only. That is exact as long as no Colorless attack in the pool flips coins in pass 1 (FEATURES_R5's audit). Re-run that audit when cards are added.

### 23. me2pt5-24 Ethan's Magcargo (Limitless, decks: 0)

Printed:
- Ability **Melt Away**: If this Pokémon has no Energy attached, it has no Retreat Cost.
- **Lava Burst** [RRR] 70×: Discard up to 5 Fire Energy from this Pokémon. This attack does 70 damage for each card you discarded in this way.

- Verdict: **(b) needs R5**
- Needs: `F44.passive`
- File: `data/effects/pokemon/new3.json`

```json
{"me2pt5-24": {
  "ability": {"trigger": "Passive", "effects": [{"op": "RequireNot", "cond": {"c": "SelfEnergyGe", "n": 1}}, {"op": "PassiveRetreat", "set": 0, "self_only": true}]},
  "attacks": {
    "Lava Burst": {"effects": [{"op": "DiscardEnergy", "who": "Self", "n": 5, "upto": true, "filter": {"kind": "Energy", "type": "Fire"}}, {"op": "PerX", "per": 70}], "damage": 0}
  }
}}
```

Uses the existing `RequireNot SelfEnergyGe 1`, since passives honour `Require`s through `passive_on`. F31's `energy_le` filter isn't needed.

### 24. sv8-147 Slaking ex (Limitless, decks: 0)

Printed:
- Ability **Born to Slack**: If your opponent has no Pokémon ex or Pokémon V in play, this Pokémon can't attack.
- **Great Swing** [CC] 280: Discard an Energy from this Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F32.core`
- File: `data/effects/pokemon/new1.json`

```json
{"sv8-147": {
  "ability": {"trigger": "Passive", "effects": [{"op": "CantAttackUnless", "cond": {"c": "Cmp", "a": {"k": "InPlay", "side": "Opp", "filter": {"ex": true}}, "op": "Ge", "b": 1}}]},
  "attacks": {
    "Great Swing": {"effects": [{"op": "DiscardEnergy", "who": "Self", "n": 1}]}
  }
}}
```

There are no Pokémon V in Standard H/I/J.

### 25. sv5-156 Perilous Jungle (Limitless, decks: 0)

Printed:
- During Pokémon Checkup, put 2 more damage counters on each Poisoned non-Darkness Pokémon (both yours and your opponent's).

- Verdict: **(b) needs R5**
- Needs: `F38.extra`
- File: `data/effects/trainers/new6.json`

```json
{"Perilous Jungle": {
  "effects": [{"op": "CheckupExtra", "status": "Poisoned", "n": 2, "side": "Both", "filter": {"not_type": "Darkness"}}]
}}
```

### 26. me2-11 Charmander (Limitless, decks: 0)

Printed:
- Ability **Agile**: If this Pokémon has no Energy attached, it has no Retreat Cost.
- **Live Coal** [R] 20

- Verdict: **(b) needs R5**
- Needs: `F44.passive`
- File: `data/effects/pokemon/new3.json`

```json
{"me2-11": {
  "ability": {"trigger": "Passive", "effects": [{"op": "RequireNot", "cond": {"c": "SelfEnergyGe", "n": 1}}, {"op": "PassiveRetreat", "set": 0, "self_only": true}]}
}}
```

### 27. me55-71 Sylveon ex (Limitless, decks: 0)

Printed:
- **Colorful Harmony** [PCC] 50×: This attack does 50 damage for each type of Basic Energy attached to all of your Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.energy`
- File: `data/effects/pokemon/new5.json`

```json
{"me55-71": {
  "attacks": {
    "Colorful Harmony": {"effects": [{"op": "CountX", "count": {"k": "EnergyTypes", "side": "Me", "where": "All", "basic_only": true}}, {"op": "PerX", "per": 50}], "damage": 0}
  }
}}
```

### 28. sv7-130 Antique Root Fossil (Limitless, decks: 0)

Printed:
- Ability **Primal Root**: As long as this Pokémon is in the Active Spot, attacks used by your opponent's Basic Pokémon cost Colorless more.
- Play this card as if it were a 60-HP Basic Colorless Pokémon. This card can't be affected by any Special Conditions and can't retreat. At any time during your turn, you may discard this card from play.

- Verdict: **(b) needs R5**
- Needs: `F48`, `GAP-A`
- File: `data/effects/trainers/new6.json`

```json
{"Antique Root Fossil": {
  "play_as": {"hp": 60, "type": "Colorless", "no_retreat": true, "status_immune": true, "ability": {"name": "Primal Root", "trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "SelfActive"}}, {"op": "PassiveOppCost", "delta": 1, "filter": {"stage": 0}}]}}
}}
```

GAP-A: FEATURES_R5 F48 gives only Jaw Fossil's ability, and nothing covers Primal Root ("attacks used by your opponent's Basic Pokémon cost Colorless more").

Add the passive `PassiveOppCost{delta, filter}` to `attack_cost_of` (P1, next to F32's CostLess work):
- for an attacker owned by player q, every working copy on side 1−q whose `Require`s hold adds `delta` Colorless when the attacker matches `filter` (`pmatch_attacker`);
- the bots see it through `attack_missing`.

### 29. sv8-145 Slakoth (Limitless, decks: 0)

Printed:
- **Take It Easy** [C] : Heal 60 damage from this Pokémon. During your next turn, this Pokémon can't retreat.

- Verdict: **(b) needs R5**
- Needs: `F42.no_retreat`
- File: `data/effects/pokemon/new1.json`

```json
{"sv8-145": {
  "attacks": {
    "Take It Easy": {"effects": [{"op": "HealSelf", "amount": 60}, {"op": "SelfNoRetreatNext"}]}
  }
}}
```

### 30. me3-67 Furfrou (Limitless, decks: 0)

Printed:
- **Hand Trim** [C] : Discard random cards from your opponent's hand until they have 5 cards in their hand.
- **Headbutt** [C] 30

- Verdict: **(b) needs R5**
- Needs: `F33`, `F33.until`
- File: `data/effects/pokemon/new1.json`

```json
{"me3-67": {
  "attacks": {
    "Hand Trim": {"effects": [{"op": "OppHandRandom", "until": 5, "dest": "Discard"}]}
  }
}}
```

An F33 extension that FEATURES_R5 doesn't have: `until: k` moves random cards until the hand has k (n = max(0, hand − k)). FEATURES_R5's F33 test for Furfrou ("5 → 4") is wrong; it should be "8 cards → 5, the 3 discarded cards are uniform".

### 31. me4-85 Magnetic Metal Energy (Limitless, decks: 0)

Printed:
- As long as this card is attached to a Pokémon, it provides Metal Energy. The Metal Pokémon this card is attached to has no Retreat Cost.

- Verdict: **(b) needs R5**
- Needs: `F41`, `F44.tool`
- File: `data/effects/energy_new7.json (and energy_new1.json, same key)`

```json
{"Magnetic Metal Energy": {
  "provides": ["Metal"],
  "holder": {"type": "Metal"},
  "effects": [{"op": "ToolRetreat", "set": 0}]
}}
```

### 32. sv6-9 Volbeat (Limitless, decks: 0)

Printed:
- **Quick Sign** [C] : If you go first, you can use this attack during your first turn. Search your deck for up to 2 Basic Pokémon and put them onto your Bench. Then, shuffle your deck.
- **Coordinated Strike** [CC] 20+: If Illumise is on your Bench, this attack does 60 more damage.

- Verdict: **(a) exact now**
- File: `data/effects/pokemon/new4.json`

```json
{"sv6-9": {
  "attacks": {
    "Quick Sign": {"effects": [{"op": "FirstTurnAttack"}, {"op": "Search", "n": 2, "filter": {"stage": 0}, "dest": "Bench"}]},
    "Coordinated Strike": {"effects": [{"op": "SkipUnless", "cond": {"c": "BenchHas", "n": 1, "filter": {"name": "Illumise"}}, "n": 1}, {"op": "BonusDamage", "amount": 60}]}
  }
}}
```

R4 `FirstTurnAttack`, as with Delibird.

### 33. sv8-131 Gholdengo (Limitless, decks: 0)

Printed:
- **Strike It Rich** [M] 30+: If this Pokémon evolved from Gimmighoul during this turn, this attack does 90 more damage.
- **Surf Back** [CCC] 100: You may shuffle this Pokémon and all attached cards into your deck.

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.evolved`
- File: `data/effects/pokemon/new4.json`

```json
{"sv8-131": {
  "attacks": {
    "Strike It Rich": {"effects": [{"op": "SkipUnless", "cond": {"c": "SelfMatch", "filter": {"evolved_this_turn": true}}, "n": 1}, {"op": "BonusDamage", "amount": 90}]},
    "Surf Back": {"effects": [{"op": "Optional", "n": 1}, {"op": "ShuffleSelfIntoDeck"}]}
  }
}}
```

This Gholdengo can only evolve from Gimmighoul (it is a Stage 1, so no Rare Candy), so "evolved this turn" is the whole condition.

### 34. sv7-86 Diancie (Limitless, decks: 0)

Printed:
- **Diffuse Reflection** [C] 40×: This attack does 40 damage for each Special Energy attached to all of your opponent's Pokémon.
- **Power Gem** [FC] 60

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.energy`
- File: `data/effects/pokemon/new2.json`

```json
{"sv7-86": {
  "attacks": {
    "Diffuse Reflection": {"effects": [{"op": "CountX", "count": {"k": "EnergyCards", "side": "Opp", "where": "All", "card": {"kind": "SpecialEnergy"}}}, {"op": "PerX", "per": 40}], "damage": 0}
  }
}}
```

### 35. sv5-148 Full Metal Lab (Limitless, decks: 0)

Printed:
- Metal Pokémon (both yours and your opponent's) take 30 less damage from attacks from the opponent's Pokémon (after applying Weakness and Resistance).

- Verdict: **(b) needs R5**
- Needs: `F36.stadium_reduce`, `F34.own_rule`
- File: `data/effects/trainers/new6.json`

```json
{"Full Metal Lab": {
  "effects": [{"op": "StadiumReduce", "amount": 30, "filter": {"type": "Metal"}}]
}}
```

Applied at step 5, after W/R. "From attacks from the opponent's Pokémon" means it doesn't apply to damage from my own attack to my own Pokémon (the F34 rule).

### 36. me3-12 Decidueye ex (Limitless, decks: 0)

Printed:
- Ability **Sniper's Eye**: If your opponent has exactly 4 cards in their hand, ignore all Colorless Energy in the costs of attacks used by this Pokémon.
- **Crushing Arrow** [GCCC] 240: Discard an Energy from your opponent's Active Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.cost`
- File: `data/effects/pokemon/new3.json`

```json
{"me3-12": {
  "ability": {"trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "Cmp", "a": {"k": "Hand", "side": "Opp"}, "op": "Eq", "b": 4}}, {"op": "CostLess", "n": 99}]},
  "attacks": {
    "Crushing Arrow": {"effects": [{"op": "DiscardEnergy", "who": "OppActive", "n": 1}]}
  }
}}
```

Needs F32's ordering fix: `CostLess{n >= 99}` applied last in `attack_cost_of`, so it also removes Colorless that other effects added (the printed text ignores all Colorless).

### 37. sv8-181 Meddling Memo (Limitless, decks: 0)

Printed:
- Your opponent counts the cards in their hand, shuffles those cards, and puts them on the bottom of their deck. If they do, they draw that many cards.

- Verdict: **(b) needs R5**
- Needs: `F46.by_opp`
- File: `data/effects/trainers/new6.json`

```json
{"Meddling Memo": {
  "effects": [{"op": "ByOpp", "n": 2}, {"op": "HandToBottom"}, {"op": "DrawX", "per": 1}]
}}
```

An empty hand gives X = 0, so nothing is drawn ("If they do"). A cheaper alternative if `ByOpp` slips: `OppHandBottomDraw{n: 0, same: true}` (draw X = cards moved). Either is exact.

### 38. sv10-122 Team Rocket's Crobat ex (Limitless, decks: 0)

Printed:
- Ability **Biting Spree**: When you play this Pokémon from your hand to evolve 1 of your Pokémon during your turn, you may choose 2 of your opponent's Pokémon and put 2 damage counters on each of them.
- **Assassin's Return** [DD] 120: You may put this Pokémon into your hand. (Discard all cards attached to this Pokémon.)

- Verdict: **(b) needs R5**
- Needs: `F35.targets`, `F39.self_to_hand`
- File: `data/effects/pokemon/new2.json`

```json
{"sv10-122": {
  "ability": {"trigger": "OnEvolve", "effects": [{"op": "PlaceCounters", "n": 2, "where": "Any", "targets": 2}]},
  "attacks": {
    "Assassin's Return": {"effects": [{"op": "Optional", "n": 1}, {"op": "SelfToHand", "discard_attached": true}]}
  }
}}
```

OnEvolve is "you may" by default (YesNo). `targets: 2` means 2 distinct picks, or fewer when fewer are legal.

### 39. sv8-28 Centiskorch (Limitless, decks: 0)

Printed:
- **Billowing Heat Wave** [R] 130: This attack also does 30 damage to each of your Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)
- **Heat Blast** [CCC] 80

- Verdict: **(b) needs R5**
- Needs: `F34.own`
- File: `data/effects/pokemon/new3.json`

```json
{"sv8-28": {
  "attacks": {
    "Billowing Heat Wave": {"effects": [{"op": "SpreadBench", "amount": 30, "side": "Own"}]}
  }
}}
```

Remove `sv8-28` from `stronger.json`.

### 40. sv8-45 Walrein (Limitless, decks: 0)

Printed:
- **Frigid Fangs** [W] 60: During your opponent's next turn, Pokémon that have 2 or less Energy attached can't attack. (This includes new Pokémon that come into play.)
- **Megaton Fall** [WW] 170: This Pokémon also does 50 damage to itself.

- Verdict: **(b) needs R5**
- Needs: `F42.atk_lock`, `F31.energy`
- File: `data/effects/pokemon/new6.json`

```json
{"sv8-45": {
  "attacks": {
    "Frigid Fangs": {"effects": [{"op": "AttackLockNext", "side": "Opp", "filter": {"energy_le": 2}}]},
    "Megaton Fall": {"effects": [{"op": "SelfDamage", "amount": 50}]}
  }
}}
```

The filter is read live, so it covers Pokémon that come into play. `energy_le` counts units (see Bastiodon).

### 41. me5-76 Fossil Quarry (Limitless, decks: 0)

Printed:
- Once during each player's turn, that player may search their deck for up to 2 Item cards that have "Antique" in their name and put them onto their Bench. Then, that player shuffles their deck.

- Verdict: **(b) needs R5**
- Needs: `F48`
- File: `data/effects/trainers/new6.json`

```json
{"Fossil Quarry": {
  "action": [{"op": "Require", "cond": {"c": "BenchSpace"}}, {"op": "Search", "n": 2, "filter": {"kind": "Item", "name_has": "Antique"}, "dest": "Bench"}]
}}
```

### 42. sv5-151 Heavy Baton (Limitless, decks: 0)

Printed:
- If the Pokémon this card is attached to has a Retreat Cost of exactly 4, is in the Active Spot, and is Knocked Out by damage from an attack from your opponent's Pokémon, move up to 3 Basic Energy cards from that Pokémon to your Benched Pokémon in any way you like.

- Verdict: **(b) needs R5**
- Needs: `F37.tool_ko`, `F31.cond`, `F31.retreat`
- File: `data/effects/trainers/new6.json`

```json
{"Heavy Baton": {
  "active_only": true,
  "ko_only": true,
  "on_damaged": [{"op": "SkipUnless", "cond": {"c": "SelfMatch", "filter": {"retreat": 4}}, "n": 1}, {"op": "MoveEnergy", "from": "Self", "to": "OwnBench", "n": 3, "upto": true, "filter": {"kind": "BasicEnergy"}}]
}}
```

- The card-level `active_only` already exists; F37 adds `ko_only` for Tool `on_damaged`.
- The Retreat Cost check is a `SkipUnless` in the list (self = the holder), so no separate `cond` field is needed.
- The trigger runs in pass 2, before KOs are processed, so the holder is still in play.
- The holder's owner picks each card and its recipient.

### 43. me2-90 Grimsley's Move (Limitless, decks: 0)

Printed:
- Look at the top 7 cards of your deck and put a Darkness Pokémon you find there onto your Bench. Shuffle the other cards and put them on the bottom of your deck. You can't use this card during your first turn.

- Verdict: **(a) exact now**
- File: `data/effects/trainers/new6.json`

```json
{"Grimsley's Move": {
  "effects": [{"op": "RequireNot", "cond": {"c": "MyFirstTurn"}}, {"op": "Search", "n": 1, "from": "Top", "look": 7, "filter": {"stage": 0, "type": "Darkness"}, "dest": "Bench", "rest": "ShuffleBottom"}]
}}
```

`rest: "ShuffleBottom"` already exists (R4, `rest_of_look`). `min: 1` is dropped: the 7 cards are looked at privately, so the player may choose to find nothing (a real choice). This is never stronger than printed.

### 44. sv6-142 Accompanying Flute (Limitless, decks: 0)

Printed:
- Reveal the top 5 cards of your opponent's deck. You may choose any number of Basic Pokémon you find there and put those Pokémon onto their Bench. Your opponent shuffles the other cards back into their deck.

- Verdict: **(b) needs R5**
- Needs: `F46.opp_top`
- File: `data/effects/trainers/new6.json`

```json
{"Accompanying Flute": {
  "effects": [{"op": "Search", "from": "OppTop", "look": 5, "n": 5, "filter": {"kind": "Pokemon", "stage": 0}, "dest": "Bench", "rest": "Shuffle"}]
}}
```

The Bench is the zone owner's (the opponent's), and their Bench size applies. I make the picks. Needs F56 (2), so that determinize keeps the window during my pick.

### 45. sv8pt5-60 Umbreon ex (Limitless, decks: 0)

Printed:
- **Moon Mirage** [DCC] 160: Your opponent's Active Pokémon is now Confused.
- **Onyx** [LPD] : Discard all Energy from this Pokémon, and take a Prize card.
- As long as this Pokémon is on your Bench, prevent all damage done to this Pokémon by attacks (both yours and your opponent's).

- Verdict: **(b) needs R5**
- Needs: `F40.take`
- File: `data/effects/pokemon/new1.json`

```json
{"sv8pt5-60": {
  "attacks": {
    "Moon Mirage": {"effects": [{"op": "Status", "status": "Confused"}]},
    "Onyx": {"effects": [{"op": "DiscardEnergy", "who": "Self", "all": true}, {"op": "TakePrizes", "n": 1}]}
  }
}}
```

### 46. sv6pt5-46 Haxorus (Limitless, decks: 0)

Printed:
- **Bring Down the Axe** [F] : If your opponent's Active Pokémon has any Special Energy attached, it is Knocked Out.
- **Dragon Pulse** [FM] 230: Discard the top 3 cards of your deck.

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.has_card`
- File: `data/effects/pokemon/new2.json`

```json
{"sv6pt5-46": {
  "attacks": {
    "Bring Down the Axe": {"effects": [{"op": "SkipUnless", "cond": {"c": "OppActiveMatch", "filter": {"has_card": {"kind": "SpecialEnergy"}}}, "n": 1}, {"op": "KnockOut", "where": "OppActive"}]},
    "Dragon Pulse": {"effects": [{"op": "Search", "n": 3, "min": 3, "from": "Top", "look": 3, "dest": "Discard", "reveal": false}]}
  }
}}
```

### 47. rsv10pt5-5 Whimsicott ex (Limitless, decks: 0)

Printed:
- **Energy Gift** [G] : Search your deck for up to 3 Basic Energy cards and attach them to your Pokémon in any way you like. Then, shuffle your deck.
- **Wondrous Cotton** [G] 50×: Your opponent reveals their hand. This attack does 50 damage for each Trainer card you find there.

- Verdict: **(b) needs R5**
- Needs: `F32.core`
- File: `data/effects/pokemon/new3.json`

```json
{"rsv10pt5-5": {
  "attacks": {
    "Energy Gift": {"effects": [{"op": "Attach", "n": 3, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Any"}, "from": "Deck"}]},
    "Wondrous Cotton": {"effects": [{"op": "CountX", "count": {"k": "Hand", "side": "Opp", "filter": {"kind": "Trainer"}}}, {"op": "PerX", "per": 50}, {"op": "Search", "from": "OppHand", "n": 0}], "damage": 0}
  }
}}
```

The reveal is the existing `Search{from: OppHand, n: 0}` trick (see Hoothoot), so F49 isn't needed. With P4 merged, `Hand{reveal: true}` can replace it.

### 48. sv8pt5-70 Archaludon (Limitless, decks: 0)

Printed:
- Ability **Metal Bridge**: All of your Pokémon that have Metal Energy attached have no Retreat Cost.
- **Iron Blaster** [MMC] 160: During your next turn, this Pokémon can't attack.

- Verdict: **(b) needs R5**
- Needs: `F44.passive`, `F31.has_energy`
- File: `data/effects/pokemon/new4.json`

```json
{"sv8pt5-70": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveRetreat", "set": 0, "side": "Me", "filter": {"has_energy": "Metal"}}]},
  "attacks": {
    "Iron Blaster": {"effects": [{"op": "CantAttackNext"}]}
  }
}}
```

### 49. me5-84 Voltaic Lightning Energy (Limitless, decks: 0)

Printed:
- As long as this card is attached to a Pokémon, it provides Lightning Energy. Attacks used by the Lightning Pokémon this card is attached to do 20 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).

- Verdict: **(b) needs R5**
- Needs: `F41`
- File: `data/effects/energy_new7.json (and energy_new1.json)`

```json
{"Voltaic Lightning Energy": {
  "provides": ["Lightning"],
  "holder": {"type": "Lightning"},
  "effects": [{"op": "ToolDamage", "amount": 20}]
}}
```

### 50. sv10-172 Team Rocket's Bother-Bot (Limitless, decks: 0)

Printed:
- Turn 1 of your opponent's face-down Prize cards face up and choose a random card from your opponent's hand. Your opponent reveals that card. You may have your opponent switch those cards. (That Prize card remains face up for the rest of the game.)

- Verdict: **(b) needs R5**
- Needs: `F49.prize_up`, `F49.prize_hand_swap`
- File: `data/effects/trainers/new6.json`

```json
{"Team Rocket's Bother-Bot": {
  "effects": [{"op": "PrizeHandSwap"}]
}}
```

Steps:
1. a random face-down Prize turns face up (a permanent `prize_up` bit);
2. a random hand card is revealed (this shares F33's random-hand helper);
3. I get a Yes/No to swap them.

If the opponent's hand is empty, only the Prize turns face up.

### 51. sv5-158 Reboot Pod (Limitless, decks: 0)

Printed:
- Attach a Basic Energy card from your discard pile to each of your Future Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F51.each_target`
- File: `data/effects/trainers/new6.json`

```json
{"Reboot Pod": {
  "effects": [{"op": "Attach", "from": "Discard", "n": 6, "filter": {"kind": "BasicEnergy"}, "to": {"filter": {"future": true}}, "each_target": true}]
}}
```

No early stop while cards and Future recipients remain. The player still picks which card goes to which Pokémon.

### 52. sv5-137 Cinccino (Limitless, decks: 0)

Printed:
- **Gentle Slap** [C] 30
- **Special Roll** [CC] 70×: This attack does 70 damage for each Special Energy card attached to this Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F32.core`, `F32.energy`
- File: `data/effects/pokemon/new1.json`

```json
{"sv5-137": {
  "attacks": {
    "Special Roll": {"effects": [{"op": "CountX", "count": {"k": "EnergyCards", "where": "Self", "card": {"kind": "SpecialEnergy"}}}, {"op": "PerX", "per": 70}], "damage": 0}
  }
}}
```

### 53. sv9-21 Magmortar (Limitless, decks: 0)

Printed:
- Ability **Magma Surge**: During Pokémon Checkup, put 3 more damage counters on your opponent's Burned Pokémon.
- **Searing Flame** [RRC] 90: Flip a coin. If heads, your opponent's Active Pokémon is now Burned.

- Verdict: **(b) needs R5**
- Needs: `F38.extra`
- File: `data/effects/pokemon/new3.json`

```json
{"sv9-21": {
  "ability": {"trigger": "Passive", "effects": [{"op": "CheckupExtra", "status": "Burned", "n": 3, "side": "Opp"}]},
  "attacks": {
    "Searing Flame": {"effects": [{"op": "CoinStatus", "status": "Burned"}]}
  }
}}
```

There is no "doesn't stack" clause, so each working copy adds 3. These are Ability counters, so `counters_ok(fx::ABILITY)` applies (F38).

### 54. sv10-113 Team Rocket's Arbok (Limitless, decks: 0)

Printed:
- Ability **Potent Glare**: As long as this Pokémon is in the Active Spot, your opponent can't play any Pokémon that has an Ability from their hand, except for Team Rocket's Pokémon.
- **Spinning Tail** [DDD] : This attack does 30 damage to each of your opponent's Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)

- Verdict: **(b) needs R5**
- Needs: `F31.not_owner`
- File: `data/effects/pokemon/new2.json`

```json
{"sv10-113": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveOppCantPlay", "filter": {"kind": "Pokemon", "has_ability": true, "not_owner": "Team Rocket"}, "active_only": true}]},
  "attacks": {
    "Spinning Tail": {"effects": [{"op": "SpreadBench", "amount": 30}], "damage": 30}
  }
}}
```

`not_owner` is a pure card field, so it can go straight into `CardFilter` (as `owner` does), with no SRef. `play_locked` is checked for every hand card in `legal_main`, so it covers both Bench plays and evolution plays.

### 55. me5-72 Antique Armor Fossil (Limitless, decks: 0)

Printed:
- Ability **Protective Armor**: As long as this Pokémon is in the Active Spot, all of your Pokémon take 10 less damage from attacks from your opponent's Pokémon (after applying Weakness and Resistance).
- Play this card as if it were a 60-HP Basic Colorless Pokémon. This card can't be affected by any Special Conditions and can't retreat. At any time during your turn, you may discard this card from play.

- Verdict: **(b) needs R5**
- Needs: `F48`
- File: `data/effects/trainers/new6.json`

```json
{"Antique Armor Fossil": {
  "play_as": {"hp": 60, "type": "Colorless", "no_retreat": true, "status_immune": true, "ability": {"name": "Protective Armor", "trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "SelfActive"}}, {"op": "PassiveReduceAll", "amount": 10, "filter": {}}]}}
}}
```

`PassiveReduceAll` already exists (the defender's −N after W/R, from the opponent's attacks only).

### 56. sv8-133 Alolan Exeggutor ex (Limitless, decks: 0)

Printed:
- **Tropical Frenzy** [GW] 150: You may attach any number of Basic Energy cards from your hand to your Pokémon in any way you like.
- **Swinging Sphene** [GWF] : Flip a coin. If heads, Knock Out your opponent's Active Basic Pokémon. If tails, Knock Out 1 of your opponent's Benched Basic Pokémon.
- Tera: As long as this Pokémon is on your Bench, prevent all damage done to this Pokémon by attacks (both yours and your opponent's).

- Verdict: **(b) needs R5**
- Needs: `F39.ko_choose`
- File: `data/effects/pokemon/new2.json`

```json
{"sv8-133": {
  "attacks": {
    "Tropical Frenzy": {"effects": [{"op": "Attach", "from": "Hand", "n": 60, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Any"}}]},
    "Swinging Sphene": {"effects": [{"op": "Flip"}, {"op": "SkipUnless", "cond": {"c": "Heads"}, "n": 2}, {"op": "SkipUnless", "cond": {"c": "OppActiveStage", "n": 0}, "n": 1}, {"op": "KnockOut", "where": "OppActive"}, {"op": "SkipUnless", "cond": {"c": "Tails"}, "n": 1}, {"op": "KnockOut", "where": "Choose", "side": "Opp", "filter": {"stage": 0}, "bench_only": true}]}
  }
}}
```

On tails the attacker picks (`PickSlot`) one unprotected Benched Basic. The KO is an effect (Mist Energy etc. block it) and not damage (Tera, Shaymin and survive effects don't apply).

### 57. me1-28 Cinderace (Limitless, decks: 0)

Printed:
- Ability **Explosiveness**: If this Pokémon is in your hand when you are setting up to play, you may put it face down in the Active Spot.
- **Turbo Flare** [C] 50: Search your deck for up to 3 Basic Energy cards and attach them to your Benched Pokémon in any way you like. Then, shuffle your deck.

- Verdict: **(b) needs R5**
- Needs: `F47.setup`
- File: `data/effects/pokemon/new3.json`

```json
{"me1-28": {
  "setup_active_any_stage": true,
  "ability": {"trigger": "Passive", "effects": []},
  "attacks": {
    "Turbo Flare": {"effects": [{"op": "Attach", "n": 3, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Bench"}, "from": "Deck"}]}
  }
}}
```

The mulligan rule is unchanged: a Basic is still required.

### 58. sv5-38 Gouging Fire ex (Limitless, decks: 0)

Printed:
- **Heat Blast** [RC] 60
- **Blaze Blitz** [RRC] 260: This Pokémon can't use Blaze Blitz again until it leaves the Active Spot.

- Verdict: **(b) needs R5**
- Needs: `F42.until_leaves`
- File: `data/effects/pokemon/new3.json`

```json
{"sv5-38": {
  "attacks": {
    "Blaze Blitz": {"effects": [{"op": "LockThisAttackNext", "until_leaves_active": true}]}
  }
}}
```

Remove `sv5-38` from `stronger.json`.

### 59. sv6-83 Girafarig (Limitless, decks: 0)

Printed:
- **Dual Headbutt** [C] 30: This attack also does 10 damage to 1 of your Benched Pokémon. (Don't apply Weakness and Resistance for Benched Pokémon.)

- Verdict: **(b) needs R5**
- Needs: `F34.own`
- File: `data/effects/pokemon/new5.json`

```json
{"sv6-83": {
  "attacks": {
    "Dual Headbutt": {"effects": [{"op": "Snipe", "amount": 10, "side": "Own"}]}
  }
}}
```

An empty Bench means no pick, and nothing happens. Damage to my own Pokémon has no W/R and no boosts, and a Benched Tera takes none.

### 60. sv8pt5-34 Espeon ex (Limitless, decks: 0)

Printed:
- **Psych Out** [PCC] 160: Discard a random card from your opponent's hand.
- **Amazez** [GPD] : Devolve each of your opponent's evolved Pokémon by shuffling the highest Stage Evolution card on it into your opponent's deck.
- As long as this Pokémon is on your Bench, prevent all damage done to this Pokémon by attacks (both yours and your opponent's).

- Verdict: **(b) needs R5**
- Needs: `F33`
- File: `data/effects/pokemon/new5.json`

```json
{"sv8pt5-34": {
  "attacks": {
    "Psych Out": {"effects": [{"op": "OppHandRandom", "n": 1, "dest": "Discard"}]},
    "Amazez": {"effects": [{"op": "Devolve", "side": "Opp", "target": "All", "dest": "Deck"}]}
  }
}}
```

### 61. me55-100 Yveltal (Limitless, decks: 0)

Printed:
- Ability **Life-Locked**: Your opponent's Active Pokémon can't be healed.
- **Dark Cutter** [DCC] 90

- Verdict: **(b) needs R5**
- Needs: `F42.no_heal`
- File: `data/effects/pokemon/new2.json`

```json
{"me55-100": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveNoHeal", "where": "OppActive"}]}
}}
```

### 62. sv6-156 Love Ball (Limitless, decks: 0)

Printed:
- Search your deck for a Pokémon with the same name as 1 of your opponent's Pokémon in play, reveal it, and put it into your hand. Then, shuffle your deck.

- Verdict: **(b) needs R5**
- Needs: `F31.name_in_play`
- File: `data/effects/trainers/new6.json`

```json
{"Love Ball": {
  "effects": [{"op": "Search", "n": 1, "filter": {"kind": "Pokemon", "name_in_play": "Opp"}}]
}}
```

A restricted search reveals its pick by default.

### 63. me2-4 Mega Heracross ex (Limitless, decks: 0)

Printed:
- **Juggernaut Horn** [GG] 100+: If this Pokémon was damaged by an attack during your opponent's last turn, this attack does that much more damage.
- **Mountain Ramming** [GGG] 170: Discard the top 2 cards of your opponent's deck.

- Verdict: **(b) needs R5**
- Needs: `F37.memory`, `F32.core`
- File: `data/effects/pokemon/new3.json`

```json
{"me2-4": {
  "attacks": {
    "Juggernaut Horn": {"effects": [{"op": "CountX", "count": {"k": "DamageTakenLastTurn"}}, {"op": "PerX", "per": 10}]},
    "Mountain Ramming": {"effects": [{"op": "MillOpp", "n": 2}]}
  }
}}
```

X holds damage / 10 (the F37 decision), so `PerX 10` adds the damage taken. It is 0 if the Pokémon wasn't damaged by an attack during the opponent's last turn.

### 64. me2pt5-125 Mega Gengar ex (Limitless, decks: 0)

Printed:
- Ability **Shadowy Concealment**: If 1 of your Darkness Pokémon is Knocked Out by damage from an attack from your opponent's Pokémon ex, that player takes 1 fewer Prize card. The effect of Shadowy Concealment doesn't stack.
- **Void Gale** [DD] 230: Move an Energy from this Pokémon to 1 of your Benched Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F40.prize`, `P2.no_stack`
- File: `data/effects/pokemon/new1.json`

```json
{"me2pt5-125": {
  "ability": {"trigger": "Passive", "no_stack": true, "effects": [{"op": "PassivePrize", "delta": -1, "ko": {"type": "Darkness"}, "by": {"ex": true}, "by_attack": true}]},
  "attacks": {
    "Void Gale": {"effects": [{"op": "MoveEnergy", "from": "Self", "to": "OwnBench", "n": 1}]}
  }
}}
```

`no_stack` is the P2-bugs (1) flag; land it with F40. The reduction also applies when Mega Gengar ex itself is KO'd.

### 65. sv10-85 Team Rocket's Chingling (Limitless, decks: 0)

Printed:
- **Chiming Commotion** [-] : Discard a random card from your opponent's hand.

- Verdict: **(b) needs R5**
- Needs: `F33`
- File: `data/effects/pokemon/new5.json`

```json
{"sv10-85": {
  "attacks": {
    "Chiming Commotion": {"effects": [{"op": "OppHandRandom", "n": 1, "dest": "Discard"}]}
  }
}}
```

### 66. sv5-34 Incineroar ex (Limitless, decks: 0)

Printed:
- Ability **Hustle Play**: Attacks used by this Pokémon cost Colorless less for each of your opponent's Benched Pokémon.
- **Blaze Blast** [RCCCC] 240: Your opponent's Active Pokémon is now Burned.

- Verdict: **(b) needs R5**
- Needs: `F32.cost`
- File: `data/effects/pokemon/new3.json`

```json
{"sv5-34": {
  "ability": {"trigger": "Passive", "effects": [{"op": "CostLess", "n": 1, "per": {"k": "Bench", "side": "Opp"}}]},
  "attacks": {
    "Blaze Blast": {"effects": [{"op": "Status", "status": "Burned"}]}
  }
}}
```

### 67. me1-110 Gumshoos (Limitless, decks: 0)

Printed:
- Ability **Evidence Gathering**: Once during your turn, you may use this Ability. Switch a card from your hand with the top card of your deck.
- **Bite** [CC] 50

- Verdict: **(b) needs R5**
- Needs: `F49.hand_top`
- File: `data/effects/pokemon/new1.json`

```json
{"me1-110": {
  "ability": {"trigger": "Activated", "effects": [{"op": "Require", "cond": {"c": "HandHas", "n": 1, "filter": {}}}, {"op": "Require", "cond": {"c": "MyDeckGe", "n": 1}}, {"op": "HandTopSwap"}]}
}}
```

This also fixes the trigger: it is `Activated` ("Once during your turn"), not `Passive`. The hand card is picked before the top card is seen.

### 68. me5-83 Shadowy Darkness Energy (Limitless, decks: 0)

Printed:
- As long as this card is attached to a Pokémon, it provides Darkness Energy. As long as the Darkness Pokémon this card is attached to is on your Bench, prevent all damage done to it by attacks from your opponent's Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F41`, `F36.tool_shield`
- File: `data/effects/energy_new7.json (and energy_new1.json)`

```json
{"Shadowy Darkness Energy": {
  "provides": ["Darkness"],
  "holder": {"type": "Darkness"},
  "effects": [{"op": "ToolShield", "damage": true, "where": "Bench"}]
}}
```

It prevents only damage from the opponent's attacks (the F34 `from_opp` rule).

### 69. sv6-100 Hisuian Arcanine (Limitless, decks: 0)

Printed:
- **Proud Fangs** [-] 30+: If your Benched Pokémon have any damage counters on them, this attack does 90 more damage.
- **Searing Flame** [FFC] 90: Your opponent's Active Pokémon is now Burned.

- Verdict: **(b) needs R5**
- Needs: `F31.damaged`
- File: `data/effects/pokemon/new2.json`

```json
{"sv6-100": {
  "attacks": {
    "Proud Fangs": {"effects": [{"op": "SkipUnless", "cond": {"c": "BenchHas", "n": 1, "filter": {"damaged": true}}, "n": 1}, {"op": "BonusDamage", "amount": 90}]},
    "Searing Flame": {"effects": [{"op": "Status", "status": "Burned"}]}
  }
}}
```

### 70. sv5-77 Scream Tail (Limitless, decks: 0)

Printed:
- **Supportive Singing** [C] : Heal 100 damage from 1 of your Benched Ancient Pokémon.
- **Hyper Voice** [CC] 40

- Verdict: **(b) needs R5**
- Needs: `F45.heal_choose`
- File: `data/effects/pokemon/new5.json`

```json
{"sv5-77": {
  "attacks": {
    "Supportive Singing": {"effects": [{"op": "Heal", "amount": 100, "target": "Choose", "where": "Bench", "filter": {"ancient": true}}]}
  }
}}
```

As with R3 `Heal{target: Choose}`, only damaged Pokémon are legal picks; with none, nothing happens.

### 71. sv5-63 Mr. Mime (Limitless, decks: 0)

Printed:
- **Look-Alike Show** [C] : Your opponent reveals their hand. You may use the effect of a Supporter card you find there as the effect of this attack.
- **Eerie Wave** [P] 20: Your opponent's Active Pokémon is now Confused.

- Verdict: **(b) needs R5**
- Needs: `F46.use_trainer`
- File: `data/effects/pokemon/new5.json`

```json
{"sv5-63": {
  "attacks": {
    "Look-Alike Show": {"effects": [{"op": "Search", "from": "OppHand", "n": 0}, {"op": "UseTrainer", "from": "OppHand", "filter": {"kind": "Supporter"}, "optional": true}]},
    "Eerie Wave": {"effects": [{"op": "Status", "status": "Confused"}]}
  }
}}
```

- The reveal uses the existing `Search{OppHand, n: 0}`.
- `UseTrainer` runs the Supporter's list 0 with NO_TARGET (a `PickSlot` for targeted ops), and the Supporter's `Require`s gate it.
- Using the effect does not count as playing a Supporter.

### 72. sv8pt5-178 Walking Wake ex (Limitless, decks: 0)

Printed:
- Ability **Azure Seas**: Damage from attacks used by this Pokémon isn't affected by any effects on your opponent's Active Pokémon.
- **Catharsis Roar** [WCC] 120+: If your opponent's Active Pokémon is affected by a Special Condition, this attack does 120 more damage.

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.status`, `F36.ignore_effects`
- File: `data/effects/pokemon/new6.json`

```json
{"sv8pt5-178": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveIgnoreEffects"}]},
  "attacks": {
    "Catharsis Roar": {"effects": [{"op": "SkipUnless", "cond": {"c": "OppActiveMatch", "filter": {"status": []}}, "n": 1}, {"op": "BonusDamage", "amount": 120}]}
  }
}}
```

Azure Seas is a passive, not an `IgnoreEffects` flag on the attack: Walking Wake ex has a Rule Box, so Iron Thorns ex-style locks must be able to switch it off.

### 73. sv5-41 Feraligatr (Limitless, decks: 0)

Printed:
- Ability **Torrential Heart**: Once during your turn, you may put 5 damage counters on this Pokémon. If you do, during this turn, attacks used by this Pokémon do 120 more damage to your opponent's Active Pokémon (before applying Weakness and Resistance).
- **Giant Wave** [WW] 160: During your next turn, this Pokémon can't use Giant Wave.

- Verdict: **(b) needs R5**
- Needs: `F36.boost_this_turn`
- File: `data/effects/pokemon/new5.json`

```json
{"sv5-41": {
  "ability": {"trigger": "Activated", "effects": [{"op": "SelfCounters", "n": 5}, {"op": "BoostThisTurn", "amount": 120}]},
  "attacks": {
    "Giant Wave": {"effects": [{"op": "LockThisAttackNext"}]}
  }
}}
```

The +120 applies to this Pokémon's attacks only, to the opponent's Active, before W/R. `SelfCounters` already exists.

### 74. me2pt5-82 Togekiss (Limitless, decks: 0)

Printed:
- Ability **Wonder Kiss**: When your opponent's Active Pokémon is Knocked Out, flip a coin. If heads, take 1 more Prize card. The effect of Wonder Kiss doesn't stack.
- **Speed Wing** [CCC] 140

- Verdict: **(b) needs R5**
- Needs: `F40.prize`, `P2.no_stack`
- File: `data/effects/pokemon/new5.json`

```json
{"me2pt5-82": {
  "ability": {"trigger": "Passive", "no_stack": true, "effects": [{"op": "PassivePrize", "delta": 1, "side": "Opp", "where": "Active", "coin": true}]}
}}
```

It applies to any KO of the opponent's Active, not only by attack damage. One coin per KO (the holder's owner flips), whatever the number of copies.

### 75. sv6-50 Milotic (Limitless, decks: 0)

Printed:
- Ability **Mentally Calm**: Your opponent's Pokémon in play and all attached cards can't be put into your opponent's hand.
- **Hydro Splash** [WCC] 100

- Verdict: **(b) needs R5**
- Needs: `F49.no_return`
- File: `data/effects/pokemon/new6.json`

```json
{"sv6-50": {
  "ability": {"trigger": "Passive", "effects": [{"op": "PassiveNoReturnToHand", "side": "Opp"}]}
}}
```

### 76. sv5-118 Iron Treads (Limitless, decks: 0)

Printed:
- Ability **Dual Core**: As long as this Pokémon has a Future Booster Energy Capsule attached, it is Fighting and Metal type.
- **Wheel Pass** [MC] 60: Move an Energy from this Pokémon to 1 of your Benched Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F36.types`
- File: `data/effects/pokemon/new4.json`

```json
{"sv5-118": {
  "ability": {"trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "SelfHasCard", "filter": {"name": "Future Booster Energy Capsule"}}}, {"op": "PassiveTypes", "types": ["Fighting", "Metal"]}]},
  "attacks": {
    "Wheel Pass": {"effects": [{"op": "MoveEnergy", "from": "Self", "to": "OwnBench", "n": 1}]}
  }
}}
```

### 77. sv6pt5-35 Yveltal (Limitless, decks: 0)

Printed:
- **Corrosive Winds** [D] : Put 2 damage counters on each of your opponent's Pokémon that has any damage counters on it.
- **Destructive Beam** [DDC] 100: Flip a coin. If heads, discard an Energy from your opponent's Active Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F31.damaged`
- File: `data/effects/pokemon/new2.json`

```json
{"sv6pt5-35": {
  "attacks": {
    "Corrosive Winds": {"effects": [{"op": "CountersEach", "n": 2, "filter": {"damaged": true}}]},
    "Destructive Beam": {"effects": [{"op": "Flip"}, {"op": "SkipUnless", "cond": {"c": "Heads"}, "n": 1}, {"op": "DiscardEnergy", "who": "OppActive", "n": 1}]}
  }
}}
```

`CountersEach` must evaluate the filter for all targets before it places any counters (a fixed set).

### 78. zsv10pt5-11 Amoonguss (Limitless, decks: 0)

Printed:
- **Dangerous Reaction** [C] 30+: If your opponent's Active Pokémon is affected by a Special Condition, this attack does 120 more damage.
- **Seed Bomb** [GC] 60

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.status`
- File: `data/effects/pokemon/new3.json`

```json
{"zsv10pt5-11": {
  "attacks": {
    "Dangerous Reaction": {"effects": [{"op": "SkipUnless", "cond": {"c": "OppActiveMatch", "filter": {"status": []}}, "n": 1}, {"op": "BonusDamage", "amount": 120}]}
  }
}}
```

### 79. me5-48 Mega Darkrai ex (Limitless, decks: 0)

Printed:
- **Dusk Raid** [DD] 110+: If your Benched Pokémon have any damage counters on them, this attack does 110 more damage.
- **Abyss Eye** [DDD] : If your opponent's Active Pokémon is affected by a Special Condition, it is Knocked Out.

- Verdict: **(b) needs R5**
- Needs: `F31.cond`, `F31.damaged`, `F31.status`
- File: `data/effects/pokemon/new1.json`

```json
{"me5-48": {
  "attacks": {
    "Dusk Raid": {"effects": [{"op": "SkipUnless", "cond": {"c": "BenchHas", "n": 1, "filter": {"damaged": true}}, "n": 1}, {"op": "BonusDamage", "amount": 110}]},
    "Abyss Eye": {"effects": [{"op": "SkipUnless", "cond": {"c": "OppActiveMatch", "filter": {"status": []}}, "n": 1}, {"op": "KnockOut", "where": "OppActive"}]}
  }
}}
```

### 80. sv6-132 Farfetch'd (Limitless, decks: 0)

Printed:
- Ability **Impromptu Carrier**: When you play this Pokémon from your hand onto your Bench during your turn, you may search your deck for a Pokémon Tool card and attach it to this Pokémon. Then, shuffle your deck.
- **Mach Cut** [C] 30: Discard a Special Energy from your opponent's Active Pokémon.

- Verdict: **(b) needs R5**
- Needs: `F51.attach_tool`
- File: `data/effects/pokemon/new1.json`

```json
{"sv6-132": {
  "ability": {"trigger": "OnBench", "effects": [{"op": "Attach", "from": "Deck", "n": 1, "filter": {"kind": "Tool"}, "to": {"where": "Self"}}]},
  "attacks": {
    "Mach Cut": {"effects": [{"op": "DiscardEnergy", "who": "OppActive", "n": 1, "filter": {"kind": "SpecialEnergy"}}]}
  }
}}
```

OnBench is "you may" by default. The recipient must have no Tool. It is a deck search, so the player may find nothing.

### 81. sv8pt5-126 Rescue Board (Limitless, decks: 0)

Printed:
- The Retreat Cost of the Pokémon this card is attached to is Colorless less. If that Pokémon's remaining HP is 30 or less, it has no Retreat Cost.

- Verdict: **(b) needs R5**
- Needs: `F44.tool`
- File: `data/effects/trainers/new6.json`

```json
{"Rescue Board": {
  "effects": [{"op": "ToolRetreat", "n": 1}, {"op": "ToolRetreat", "set": 0, "cond": {"c": "SelfHpLeftLe", "n": 30}}]
}}
```

Uses the existing R4 cond `SelfHpLeftLe` (self = the holder), so F31 isn't needed.
