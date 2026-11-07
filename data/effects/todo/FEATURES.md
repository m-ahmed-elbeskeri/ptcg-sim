# Engine features to make every approximated card exact

Source: `data/effects/todo/approx_all.json`. It lists 211 cards with 6,112 deck-slots in total ("decks" below means the
`decks_playing` sum). Every approx note was read against the printed text and the current engine
(`src/cards.rs`, `src/state.rs`, `src/engine.rs`, `src/bots.rs`).

The notes reduce to **27 card-mechanic features (F01–F27)** plus **2 engine-integrity features (F28, F29)**, 29 in total:
- F01 is data-only and needs no engine work.
- F10 (decision core) and F17 (pausable attacks) are infrastructure that other features build on.
- F28 converts *every* remaining engine-made choice into a player decision.
- F29 removes the determinize information leak with opponent-decklist prediction.
- The rest are mechanics.

Design principle (required): **the engine never makes a choice that belongs to a player.**
- Every "choose", "any way you like", "you may", "up to", "1 of your…" and every cost payment with alternatives is an Action of the deciding player.
- Randomness (coins, shuffles) stays in the RNG.

After all four rounds, every card is exact by the rules. §6 lists the residual caveats, which are bot-information and capacity limits, not rules gaps.

Section 1–4 headings give each feature's round as `[R#]`. The section grouping is thematic; §0.2 is the authoritative round plan.

Conventions used below:
- JSON follows the existing style: `{"op": ...}` effects, `{"c": ...}` conditions, CardFilter fields.
- "pass 0 / pass 1" refers to the attack interpreter in F17. Pass 0 is pre-damage and pass 1 is post-damage.
- `EffRef` = `{card: u16, list: u8, idx: u8}`, a pointer back to the immutable effect in the `Pool`. It is used so the
  `Copy` game state never stores a `CardFilter`, which is about 110 bytes and grows by 2×33 bytes with the new name fields.
- Effort units: S = 1, M = 2, L = 3, XL = 4.

---------------------------------------------------------------------------------------------------

## 0. Summary tables

### 0.1 Features ordered by decks unblocked per unit of effort

"Touched" is the sum of `decks_playing` over cards that need the feature. F10 and F17 also count the decks of
the cards that need them only as a prerequisite (marked *).

| # | Feature | Effort | Cards | Decks touched | Decks/effort | Round |
|---|---|---|---|---|---|---|
| F02 | Once-per-turn limits by ability name / name group | S 1 | 7 | 1442 | 1442 | 1 |
| F10 | Decision core (ChoiceKind: Card / Slot / Energy / YesNo / Amount / Opt; Sel & X registers) | XL 4 | 1 (+188*) | 2646* | 661 | 1 |
| F01 | Data-only re-encodes with existing ops | 0.5 | 12 | 304 | 608 | 1 |
| F11 | Search v2 (alt filters, distinct types, min, rest→bottom/discard, ordered top, known-top) | M 2 | 13 | 1051 | 525 | 2 |
| F12 | Attach v2 (recipient filters, one-target, chosen recipients, Sel follow-ups) | M 2 | 14 | 747 | 373 | 2 |
| F03 | Condition / filter / small-op pack | M 2 | 36 | 655 | 328 | 1 |
| F04 | Weakness changes | S 1 | 2 | 217 | 217 | 1 |
| F17 | Pausable attacks (resumable attack interpreter, `Optional`) | L 3 | 21 (+28*) | 550* | 183 | 1 |
| F14 | Chosen energy discard / move (any amount, by type, to deck/hand, X count) | M 2 | 14 | 293 | 146 | 2 |
| F13 | Hand choices beyond the F28 conversions (revealed hand, both-discard, DrawX, hand→top) | M 2 | 11 | 167 | 84 | 2 |
| F28 | **No engine-made choices:** convert every existing heuristic choice in engine.rs | L 3 | 6 | 237 (+ every exact card using those ops) | 79+ | 1 |
| F06 | Locks (per-attack, play locks, ability-lock passives, counter-move lock) | M 2 | 12 | 217 | 108 | 2 |
| F19 | Effect immunity and conditional shields | L 3 | 16 | 283 | 94 | 3 |
| F15 | Trainer modes, second targets, target restrictions, tool removal, swap/scoop | M 2 | 12 | 146 | 73 | 2 |
| F20 | Cost modifiers (attack and retreat) | M 2 | 10 | 167 | 83 | 3 |
| F05 | Status immunity / cure | S 1 | 7 | 77 | 77 | 2 |
| F18 | Multi-target damage, filtered/scaled targets, counter movement | L 3 | 15 | 106 | 35 | 3 |
| F21 | Conditional energy provision (+HP energy) | M 2 | 5 | 131 | 65 | 3 |
| F22 | Extra attack (Festival Lead) | M 2 | 3 | 125 | 62 | 3 |
| F07 | Prize modifiers and KO-by-attack tracking | M 2 | 6 | 122 | 61 | 2 |
| F16 | Stadium once-per-turn actions | M 2 | 9 | 114 | 57 | 2 |
| F29 | Opponent-decklist prediction for `determinize` (removes the info leak) | L 3 | 0 | all games (bot honesty) | — | 2 |
| F23 | End-of-turn and after-attack triggers (Ignition, Powerglass, Boomerang) | S 1 | 3 | 53 | 53 | 3 |
| F26 | Evolution rules (same-turn, alt-source, from deck, devolve) | M 2 | 7 | 105 | 52 | 4 |
| F25 | Attack copying | L 3 | 6 | 126 | 42 | 4 |
| F27 | 8-slot Bench (Area Zero Underdepths) | L 3 | 1 | 121 | 40 | 4 |
| F24 | Retaliation / on-damaged / on-KO triggers | M 2 | 6 | 52 | 26 | 3 |
| F09 | Passive damage / HP modifiers | M 2 | 9 | 44 | 22 | 3 |
| F08 | Survive-a-KO effects | S 1 | 3 | 21 | 21 | 3 |

### 0.2 Rounds

The cumulative counts were computed with every card's full dependency set (prerequisites included):

| Round | Features | Cards fully exact (cumulative) | Decks (cumulative) |
|---|---|---|---|
| **R1: player-owned decisions everywhere, plus cheap wins** | F01 F02 F10 F17 F28 F03 F04 | 44 | 2,452 (40%) |
| **R2: choice-driven card mechanics and honest determinize** | F05 F06 F07 F11 F12 F13 F14 F15 F16 F29 | 130 | 4,847 (79%) |
| **R3: damage pipeline and passives** | F18 F19 F09 F08 F24 F20 F21 F23 F22 | 197 | 5,760 (94%) |
| **R4: structural** | F25 F26 F27 | 211 | 6,112 (100%) |

R1 order:
1. F01 and F02. These are independent; land them first.
2. F10, then F17, then F28. The core, then attack pausing, then the audit conversion of every heuristic.
3. F03 and F04.

F28 also changes the behaviour of many cards that are *not* in approx_all.json, e.g. Ultra Ball discards, Boss's Orders-style gusts in abilities, `AccelFromDiscard` recipients and Snipe targets. That is the point: after R1, the engine contains no `hint_*` call outside `bots.rs`.

In R3, F19, F09, F08 and F24 are deliberately done together, because they all go through one new canonical damage function (§3.0).

### 0.3 Which heuristics become real decisions

**All of them** (F28 has the complete audit). The ones that most change outcomes:
- Hand discards: costs like Trade, Gwynn, Morty's and Iris's. Note that every existing `discard: n` Trainer (Ultra Ball style) silently benefits too.
- Opponent self-discards (Xerosic's Machinations, Hand Trimmer).
- Crispin's types and recipient.
- Energy recipients: Rosa's Encouragement, Punk Up, Janine's Secret Art, and all `Accel*`.
- The own switch target of Prime Catcher, Giovanni and Pecharunt.
- Attack targets: `DamageAny`, `Snipe`, multi-target, `ToTarget`.
- The X-count discards: Bellowing Thunder, Rocket Feathers, Erasure Ball, Garland Ray.
- "You may" attack options: Torrential Pump, Metallic Hammer, Ninja Spinner.
- The Drakloak pick, the Ciphermaniac order, the Brock's mode and the Kieran mode.
- Copy-attack choice and the Torment choice.

These are also real choices, but low-impact; bots resolve them with the engine's current heuristic as the hint:
- Alakazam counter moving (1 counter per decision).
- Arboliva's 6 picks.
- Powerglass's energy type.
- Lumiose Galette's condition choice.

**Rule for bots:** move the current engine heuristics into `pub fn hint_*` and have `heuristic_score` give the hinted move +100:
- `best_target`, `distribute`, `accel_target`, `best_bench`, `pay_discard` scoring, `auto_search` score.

Then `HeuristicAgent` plays exactly as today, so the rollout policy is unchanged. Greedy and MCTS gain the real choice.
A phase with exactly one legal move is never surfaced: `legal()` returns one action and the agents already short-circuit it.

---------------------------------------------------------------------------------------------------

## 1. Card-text features without heavy infrastructure (rounds per heading)

### F01. [R1] Data-only re-encodes (existing ops already suffice)

These need no engine change. Fix the JSON and drop the `approx` note.

| Card | Decks | Exact encoding |
|---|---|---|
| Duskull sv8pt5-35 | 98 | `Come and Get You`: `[{"op":"BenchFromDiscard","n":3,"filter":{"name":"Duskull"}}]`. All targets are identical, so the heuristic pick is exact. |
| Dudunsparce ex sv9-121 | 72 | `Destructive Drill`: `[{"op":"IgnoreEffects"}]` |
| N's Zekrom me2pt5-155 | 45 | `Shred`: `[{"op":"IgnoreEffects"}]` |
| Crustle sv10-12 | 26 | `Superb Scissors`: `[{"op":"IgnoreEffects"}]` |
| Team Rocket's Archer me2pt5-201 | 21 | `{"op":"Require","cond":{"c":"KoLastTurnMatch","filter":{"owner":"Team Rocket"}}}` |
| Cornerstone Mask Ogerpon ex sv6-112 (Demolish half) | 14 | `Demolish`: `[{"op":"IgnoreWR"},{"op":"IgnoreEffects"}]`. The ability half is in F03. |
| Dhelmise me5-39 | 11 | `[{"op":"SkipUnless","cond":{"c":"DiscardHas","n":4,"filter":{"ability":"Hide 'n' Sneak"}},"n":1},{"op":"BonusDamage","amount":140}]` |
| Mega Starmie ex me3-21 | 9 | `Nebula Beam`: `[{"op":"IgnoreWR"},{"op":"IgnoreEffects"}]` |
| Harlequin rsv10pt5-83 | 3 | `[{"op":"Flip"},{"op":"SkipUnless","cond":{"c":"Heads"},"n":1},{"op":"BothShuffleDraw","me":5,"opp":3},{"op":"SkipUnless","cond":{"c":"Tails"},"n":1},{"op":"BothShuffleDraw","me":3,"opp":5}]`. `run_effects` already evaluates SkipUnless in order. |
| Froakie sv6-56 | 2 | `Flock`: `Search{n:2, filter:{"name":"Froakie"}, dest:"Bench"}`. Identical copies, so the auto-pick is exact. |
| Jirachi ex me55-102 | 2 | `Swift`: `[{"op":"IgnoreWR"},{"op":"IgnoreEffects"}]` |
| Galvantula ex sv7-51 | 1 | `Charged Web` with `OppActiveEx` is exact: no Pokémon V is legal in the current format. Drop the note. If V ever re-enters, add a `"v"` tag and a `v` filter field. |

Mega Lopunny ex's `Spiky Hopper` (IgnoreEffects) is also data-only, but the card still needs F03 for Gale Thrust.

**Test:** `cargo test` with `python -I tools/build_pool.py`. Assert that the approx count drops by 12.

---

### F02. [R1] Once-per-turn limits by ability name / name group (S)

**JSON (ability object):**
```json
"ability": {"trigger":"Activated", "limit":"name", "effects":[...]}
"ability": {"trigger":"OnBench", "limit_group":"Last-Ditch", "effects":[...]}
"ability": {"trigger":"Activated", "limit":"unlimited", "effects":[...]}
```
- `"limit":"name"` means "You can't use more than 1 <this ability name> Ability each turn".
- `"limit_group":"X"` means "more than 1 Ability that has X in its name". Every ability whose name contains X shares the group, and the builder interns X.
- `"limit":"unlimited"` means "as often as you like" (Mega Venusaur ex Solar Transfer).

**State:**
- `CardDef.ability_group: u16`: 0 = none, otherwise an interned id built in `Pool::from_json` from `limit`/`limit_group`.
- `Player.groups_used: [u16; 4]` and `Player.n_groups: u8`, 9 bytes. Reset in `begin_turn`.
- `Player.unlimited_uses: u8`, reset in `begin_turn`. This is a safety cap of 16 uses per turn so that bots cannot loop Solar Transfer back and forth forever. No real deck reaches 16.

**Semantics:**
- An ability with a group is unusable if the group id is in `groups_used`.
- Using it, or having an OnBench/OnEvolve trigger fire, pushes the id.
- The per-Pokémon `ability_turn` check remains. "unlimited" skips `ability_turn`.

**Hooks:**
- `legal_main` ability loop: add the group check.
- `step(Action::Ability)`: record the group.
- `trigger()`: check and record the group for OnBench/OnEvolve, e.g. a second Meowth ex played the same turn does nothing.

**Bots:** none.

**Test:**
- Two Fezandipiti ex in play, `ko_last_turn = true`. After `Ability(s1)`, `legal()` contains no `Ability(s2)`.
- Two Meowth ex benched in one turn: only the first searches.

**Unblocks (1442):**
- Fezandipiti ex me2pt5-142 (623)
- Meowth ex me3-62 (558)
- Mega Kangaskhan ex me1-104 (167)
- Pecharunt ex sv8pt5-163 (56, also needs F03 and F10)
- Fan Rotom me2pt5-171 (21, also F03 `MyFirstTurn`)
- Lunatone me2pt5-105 (14)
- Mega Venusaur ex me1-3 (3, also F14)

Lunatone's exact encoding: `[{"op":"Require","cond":{"c":"InPlayHas","n":1,"filter":{"name":"Solrock"}}}, {"op":"Require","cond":{"c":"HandHas","n":1,"filter":{"kind":"BasicEnergy","type":"Fighting"}}}, {"op":"DiscardFromHand","n":1,"filter":{"kind":"BasicEnergy","type":"Fighting"}}, {"op":"Draw","n":3}]` with `"limit":"name"`. The discard choice among identical Fighting Energy is moot.

---

### F03. [R1] Condition / filter / small-op pack (M)

Many small, independent additions. Each one is a few lines in `cond()`, `CardFilter::matches()` or `apply_effect` / `do_attack`.

**CardFilter fields** (all `Option`, `#[serde(default)]`):

| Field | Meaning |
|---|---|
| `not_name: Name32` | name ≠ |
| `name_has: Name32` | card name contains the substring (e.g. "Colress") |
| `has_ability: bool` | Pokémon has / doesn't have an Ability |
| `not_ability: Name32` | ability name ≠ (Flutter Mane exception) |
| `types: [EType]` | stored as a `u16` mask; type ∈ set. Used for X-Boot `["Psychic","Metal"]` |
| `future`, `ancient: bool` | tag checks |
| `ability_kos_self: bool` | the ability contains `KnockOutSelf`. Computed into `CardDef.ab_flags` at load, for Damp. |
| `evolves_from: Name32` | resolved to a name_id at load (Rainbow DNA, F26) |

Also add `FKind::ItemOrTool`.

**Conditions** (`Cond`):

| Cond | True when |
|---|---|
| `MyDeckGe{n}` | my deck has ≥ n cards |
| `ActiveMatch{filter}` | my Active (not need_active) matches |
| `BenchHas{n,filter}` | ≥ n of my Benched match |
| `AllInPlay{filter}` | every Pokémon I have in play matches |
| `MyFirstTurn` | `turn == 1` and I'm first, or `turn == 2` and I'm second |
| `WentFirst` | `first == p` |
| `OppActiveCountersEq{n}` | the opponent's Active has exactly n counters |
| `OppDiscardHas{n,filter}` | opponent discard |
| `PlayedSupporter{filter}` | I played a Supporter from hand this turn matching filter. New `Player.supporter_card: u16`, set in `play_trainer`, reset in `begin_turn`. |
| `SelfMovedUp` | `slot.up_turn == turn`. New `Slot.up_turn: u16`, set whenever a Benched Pokémon becomes Active during its owner's turn (see `swap_active` below). |
| `SelfHealed` | `slot.healed_turn == turn`. New `Slot.healed_turn: u16`, set by every heal that removes ≥10. |
| `SharedTypeInPlay` | some type of mine equals some type of the opponent's in play |
| `AllyAttackedLastTurn{filter}` | `Player.last_atk_turn == turn-2` and the card matches and `last_atk_uid != self uid`. New `Slot.uid: u8` (a per-player counter, assigned in `put_in_play`), `Player.last_atk_uid: u8`, `last_atk_card: u16`, `last_atk_idx: u8`, `last_atk_turn: u16`. |
| `UsedAttackLastTurn{name: Name32}` | same tracking, compared by attack name |
| `SelfHasCard{filter}` | an attached energy or tool card matches (Team Rocket's Energy, Genesect's Tool) |
| `SelfHasStatus` | target==0 and status≠0 |
| `StadiumIs{filter}` | the Stadium in play matches (Festival Grounds) |
| `XGe{n}` | X register ≥ n (F10) |
| `SelHasActive` | Sel contains slot 0 (F10) |

**Negation ops:** `{"op":"RequireNot","cond":…}` and `{"op":"SkipIf","cond":…,"n":k}`. These avoid recursive `Cond`.

**Small ops:**

| Op | Semantics / hook |
|---|---|
| `FailUnless{cond}` | Attack: if false, the attack does nothing (no damage, no effects). It is distinct from `Require`, because the attack stays usable. In pass 0, set `fail`. |
| `IgnoreResistance` | Attack flag `no_res` only. |
| `KnockOut{where:"OppActive"\|"BothActive"}` | Sets `damage = hp` (it is not damage, so prevention/reduction don't apply). F19 effect immunity applies to the opponent's side. Replaces the `PlaceCounters 255` hack. |
| `CantAttackUnless{cond}` | Passive ability on the attacker. `legal_main` checks `passive_on(p,0)` before listing attacks (TR Mewtwo ex Power Saver). |
| `HealAll{amount, where:"Bench"}` | Adds `where` (Leafeon ex Moss Agate). |
| `SpreadBench{amount, both:true}` | Also damages my Bench (Gloom). Respects bench_protected per side. |
| `CountersEach{n, both:true, filter}` | Cofagrigus sv8-83: 6 on every Pokémon with an Ability. F19 applies per target. |
| `PerEnergy{per, etype}` | `etype` optional: count `ecount[t]+eany` of the attacker (Morpeko, Mega Meganium, Genesect). |
| `PerInPlay{per, filter, side:"Me"\|"Opp"}` | TR Spidops Rocket Rush |
| `PerOppDiscard{per, filter}` | N's Darmanitan |
| `PerBenchCounters{per, filter}` | Cynthia's Spiritomb: counters on my Benched matches |
| `OwnActiveStatus{status}` | Trainer/ability: my Active gets a condition (Pecharunt, Janine). Same as `SelfStatus`, but usable outside attacks. |
| Trainer field `"first_turn":"if_first"` | Supporter usable on turn 1 only if I went first. `first_turn_ok` becomes an enum `{No, Yes, IfFirst}`. |
| `PassiveBoost{…, self_only:bool, vs:CardFilter}` | The existing passive gets the new fields (Galvantula, Okidogi → F09 uses this). |
| `PassiveImmune{filter:{has_ability:true}}` | Works once the `has_ability` filter field exists (Cornerstone Mask Ogerpon ex). |

**`swap_active(q, b)` helper:** replace every `slots.swap(0, b)` and every `rotate` in gust, switch, retreat, promote and `OppSwitchOut`:
- swap the slots;
- clear `status`;
- clear the old Active's attack-applied effects (F06 `clear_attack_effects`);
- set `up_turn = turn` on the new Active if `q == cur`.

**Test:**
- One test per cond.
- Thwackey's Boom Boom Groove is legal only with Dipplin Active.
- Ariana draws to 8 only when all Pokémon are Team Rocket's.

**Unblocks (655):**
- Dudunsparce sv8pt5-80 (208): `[{"op":"SkipUnless","cond":{"c":"MyDeckGe","n":1},"n":2},{"op":"Draw","n":3},{"op":"ShuffleSelfIntoDeck"}]`
- Pecharunt ex (56, also needs F10)
- Team Rocket's Factory (40, also needs F16)
- Thwackey (32)
- Kyurem (31, also F18/F20)
- Team Rocket's Articuno (24, also F19)
- Ariana (23): `[{"op":"SkipUnless","cond":{"c":"AllInPlay","filter":{"owner":"Team Rocket"}},"n":2},{"op":"DrawUntil","n":8},{"op":"SkipIf",…,"n":1},{"op":"DrawUntil","n":5}]`
- Giovanni (23, also F15)
- Proton (23)
- Fan Rotom (21)
- Mega Lopunny ex (21)
- N's Darmanitan (21)
- Mega Absol ex (20, also F13/F17)
- Annihilape sv8-100 (14)
- Cornerstone Mask Ogerpon ex (14)
- Solrock (14)
- TR Mewtwo ex (10, also F14)
- TR Spidops (10, also F12)
- Enamorus (8)
- Cynthia's Gible (7)
- Cynthia's Spiritomb (6)
- TR Kangaskhan ex (4)
- Terapagos ex (4, also F19): `RequireNot MyFirstTurn`
- Community Center (3)
- Chi-Yu (2)
- Genesect me2-8 (2)
- Haxorus (2)
- Leafeon ex (2)
- Sylveon ex (2)
- Vileplume (2)
- Cofagrigus sv8-83 (1)
- Gloom (1)
- Koraidon sv8-116 (1)
- Marnie's Morpeko (1)
- Mega Meganium ex (1)
- Carmine (1)

---

### F04. [R1] Weakness changes (S)

**JSON:**
- `{"op":"PassiveWeakness","filter":{"type":"Dragon"},"etype":"Psychic"}` (Passive ability). Meaning: "The Weakness of each of your opponent's <filter> Pokémon in play is now <etype>".
- `{"op":"NoWeaknessNext"}` (attack): "During your opponent's next turn, this Pokémon has no Weakness".

**State:** `Slot.no_weak_turn: u16`.

**Semantics:** `fn weakness_of(&self, pool, q, s) -> Option<EType>`:
1. If `no_weak_turn == turn`, return None.
2. Otherwise, if any working `PassiveWeakness` of player `1-q` matches the card, return its etype. Multiple copies don't stack: the first match wins.
3. Otherwise use the printed weakness.

This is applied at the Weakness step (×2) of the damage pipeline. It is not an "effect on the opponent's Active", so `IgnoreEffects` does not bypass it, but `IgnoreWR`/`NoWeakness` do.

**Hooks:**
- `do_attack` weakness check.
- `DamageAny` and the F18 target damage.
- `bots.rs` lines 87 and 143: replace `dd.weakness` with `g.weakness_of(...)`.

**Test:** Clefairy ex in play vs an opponent's Dragon Active. A Psychic attacker of 100 deals 200, and Clefairy itself (Psychic) also gets ×2.

**Unblocks (217):** Lillie's Clefairy ex me2pt5-76 (216), Archaludon ex sv8-130 (1).

---

### F05. [R2] Status immunity and cure (S)

**JSON:**
- Stadium: `{"op":"NoStatus","filter":{},"has_energy":true}` (Festival Grounds: Pokémon with any energy attached).
- Energy field: `"status_immune": {"type":"Water"}`. This is a holder filter (Bubbly Water Energy).
- Ability: `{"op":"PassiveStatusImmune","statuses":["Asleep"]}` (Insomnia). An empty list means all.
- Ops:
  - `CureStatus` on a trainer target: clears `status` if target == 0 (Pokémon Center Lady: `[Heal 60, CureStatus]`).
  - `CureOne`: removes one condition. Lumiose Galette is a `PickOpt` among present conditions; the hint is the worst one (Para > Asleep > Conf > Burn > Poison).
  - `SelfCure` (attack, Arboliva Aroma Shot).
  - `OppStatus{status}` (trainer, Lisia's Appeal → Confused).

**Semantics:**
- `fn status_immune(q, st) -> bool` looks at the Active: stadium, attached energy holder filter, and passive.
- `inflict()` returns early if immune.
- "Recovers from all conditions": call `cure_if_immune(q)` after `attach_energy`, energy removal, playing a Stadium, `swap_active`, evolve, and at the start of `checkup()`.

**State:** none.

**Test:**
- Festival Grounds in play: Poison does nothing to an Active with energy.
- Attaching energy to a Poisoned Active cures it.

**Unblocks (77):**
- Festival Grounds sv6-149 (41)
- Pokémon Center Lady me1-123 (18)
- Arboliva ex (8, also F18)
- Lisia's Appeal (4, also F15)
- Bubbly Water Energy (3)
- Hoothoot (2)
- Lumiose Galette (1, also F15)

---

### F06. [R2] Locks: per-attack, play locks, ability-lock passives, counter-move lock (M)

#### a) Per-attack lock

**JSON:**
- `{"op":"LockThisAttackNext"}`: "During your next turn, this Pokémon can't use <this attack>". It replaces `CantAttackNext` on Impact Blow, Mega Brave and Brave Slash.
- `{"op":"LockDefenderAttack"}` (Torment): the attacker picks one of the Defending Pokémon's attacks via `PickOpt`, which needs F10/F17. Its hint is the defender's highest-damage payable attack.

**State:** `Slot.atk_lock: u8` (bit mask by attack index) and `Slot.atk_lock_turn: u16`.

**Semantics:** `legal_main` skips attack i if `atk_lock_turn == turn && atk_lock & (1<<i)`. The lock is set with turn+2 (own) or turn+1 (defender).

#### b) Play locks

**JSON:**
- `{"op":"OppEvolveLock"}` (Bronzong): "can't play Pokémon from hand to evolve" during the opponent's next turn.
- `{"op":"OppStadiumLock"}` (Chi-Yu, applied only if a Stadium was discarded: `DiscardStadium{"opp_only":true}` sets X=1 and is followed by `SkipUnless XGe 1`).
- Passive `{"op":"PassiveOppCantPlay","filter":{"kind":"ItemOrTool"},"active_only":true}` (Jellicent ex Oceanic Curse).
- Passive `{"op":"PassiveOppCantPlay","filter":{"ace_spec":true}}` with `Require SelfHasCard{filter:{"kind":"Tool"}}` (Genesect ACE Nullifier). This needs an `ace_spec` filter field, read from tag ACE_SPEC.

**State:** `Player.evolve_lock_turn: u16` and `Player.stadium_lock_turn: u16`, next to `item_lock_turn`.

**Hook:** In `legal_main`, compute once per call: `opp_play_locks = list of (EffRef)` from the opponent's working passives. Skip hand cards that match. It also applies to Evolve actions, and to Rare Candy (an Item).

#### c) Ability-lock passives

**JSON:**
```json
{"op":"PassiveAbilityLock","side":"Opp","where":"Active","filter":{"not_ability":"Midnight Fluttering"},"self_active":true}
{"op":"PassiveAbilityLock","side":"Both","where":"All","filter":{"rule_box":true,"future":false},"self_active":true}
{"op":"PassiveAbilityLock","side":"Both","where":"All","filter":{"ability_kos_self":true}}
```
These are Flutter Mane, Iron Thorns ex and Psyduck Damp.

**Semantics:** `abilities_off(pool, d)` becomes `ability_off(pool, q, s)`:
- the stadium `NoAbilities`, OR
- any working lock passive in play whose side, where and filter match.

To avoid recursion, a lock source's own working status is evaluated with stadium locks only. This matters for Iron Thorns, which is Future and therefore exempt anyway.

Call sites to change: `passive_on`, `legal_main`, `trigger`, `checkup`.

**Performance:** keep `Pool.any_ability_lock: bool`. When false, skip the scan.

#### d) Counter-move lock

`{"op":"PassiveNoCounterMove"}` (Patrat). Every op that *moves* counters checks it: F18 `MoveCountersChoose`, and the existing `MoveCounters`.

#### Clearing on bench / evolve

`clear_attack_effects(q, s)` is called by `swap_active` (the old Active) and by `evolve_slot` / devolve. It zeroes these fields of the slot:
- `no_attack_turn`, `no_retreat_turn`, `shield_turn`, `reduce_turn`, `weaken_turn`
- `atk_lock_turn`, `cost_up_turn`, `no_weak_turn`, `retal_turn`

This is the real rule: effects of attacks end when the Pokémon moves to the Bench or evolves. It also fixes current minor inaccuracies for the existing ops.

**Bots:** `attack_estimate` must respect `atk_lock`.

**Tests:**
- Koraidon ex used Impact Blow: next turn Orichalcum Fang is legal and Impact Blow isn't.
- Flutter Mane Active: the opponent's Active ability is not listed.
- Damp: Cursed Blast-type abilities are not listed, on both sides.

**Unblocks (217):**
- Psyduck (70)
- Genesect sv6pt5-40 (45)
- Koraidon ex (28, also F07)
- Patrat (20)
- Flutter Mane (13)
- TR Murkrow (13, also F17)
- Bronzong (10)
- Mega Lucario ex (10)
- Iron Thorns ex (3, also F14/F17)
- Chi-Yu (2)
- Jellicent ex (2)
- Hop's Zacian ex (1)

---

### F07. [R2] Prize modifiers and KO-by-attack tracking (M)

**JSON:**
- Supporter (Briar): `{"op":"TurnPrizeBonus","n":1,"attacker":{"tera":true},"active_only":true}`.
- Attack (Unown Mysterious Signal): `{"op":"ExtraPrizeIfKo","n":1}`.
- Tool field (Lillie's Pearl): `"prize_reduce": {"n":1,"holder":{"owner":"Lillie"}}`.
- Energy field (Legacy Energy): `"prize_reduce": {"n":1,"once_per_game":true}`.
- Cond fields: `{"c":"KoLastTurnMatch","filter":{…},"by_attack":true}` and `{"c":"KoLastTurn","by_attack":true}`.

**State:**
- `Slot.atk_hit_turn: u16`: set to `turn` whenever *damage* (not counters) from an attack is put on the slot.
- `Player.prize_bonus: u8`, `Player.prize_bonus_ref: EffRef`: the attacker filter, valid this turn, reset in `begin_turn`.
- `Game.atk_extra_prize: u8`: per attack, reset at attack start.
- `Player.legacy_used: bool`.
- `Player.ko_by_atk: u8` (bit k ↔ `ko_cards[k]`) and `Player.ko_last_by_atk: u8`.

**Semantics:**
- `process_kos(pool, by_attack: bool)`. `after_attack` passes true; `midturn` and `checkup` pass false.
- A KO counts as "by damage from an attack from the opponent's Pokémon" iff `by_attack && slot.atk_hit_turn == turn && q != cur`.
- For such KOs, compute the prizes taken:
  - start from the base prize count;
  - add `atk_extra_prize`;
  - add `prize_bonus`, if the slot was the Active (index 0 before removal) and the attacker card matches the filter;
  - subtract the tool `prize_reduce` if the holder matches;
  - subtract the energy `prize_reduce` if `!legacy_used`, then set `legacy_used`;
  - clamp at ≥ 0.
- The ko_cards bit is set accordingly.

**Hook:** `process_kos` and every attack damage application site. With F09 they all route through one function, `deal_attack_damage`.

**Test:**
- Briar played, Tera attacker KOs a 2-prize ex: 3 prizes taken.
- Lillie's Pearl on a KO'd Lillie's Clefairy ex: 1 taken.
- Legacy Energy works only once.

**Unblocks (122):**
- Briar (39)
- Koraidon ex (28, also F06)
- Lillie's Pearl (28)
- Legacy Energy (17)
- Unown (9)
- Hop's Trevenant (1)

---------------------------------------------------------------------------------------------------

## 2. Decision core and choice-driven mechanics (rounds per heading)

### F10. [R1] Decision core (XL)

This generalizes `Phase::Choose` from "pick cards from a deck/discard zone" into one generic decision mechanism that
**every** op reuses: F11–F28 all open decisions only through it. The design keeps `Game: Copy` and small.

**State (replaces `Choice`):**
```rust
#[repr(u8)] pub enum Zone8 { Deck, Discard, Hand, OppHand, Top, Bottom, Prizes }   // where PickCard looks
#[repr(u8)] pub enum ChoiceKind {
    PickCard,    // a card from zone `zone` (look-window for Top/Bottom)          -> Action::Pick(card_id)
    PickSlot,    // a Pokémon: sides mask + where + filter from `eff`             -> Action::PickSlot(code)
    PickEnergy,  // an attached card (energy or tool) on slot `ctx_slot`          -> Action::Pick(card_id)
    YesNo,       // "you may" (Optional, trigger optional, mulligan extra draw)  -> Action::PickOpt(0|1)
    PickAmount,  // a number lo..=hi (devolve depth, mulligan draws "up to")     -> Action::PickOpt(k)
    PickOpt,     // one of n_opts enumerated payloads in `opts` (modes, copied attacks, conditions) -> Action::PickOpt(i)
}
pub struct Choice {
    pub kind: ChoiceKind,
    pub zone: Zone8,
    pub eff: EffRef,          // effect that opened it: filters, flags and `to` are read from the Pool (no inline CardFilter)
    pub look: u8, pub dest: Dst,
    pub left: u8, pub min: u8, pub picked: u8, pub picked_alt: u8,
    pub sides: u8,            // PickSlot: bit0 actor's own, bit1 actor's opponent
    pub lo: u8,               // PickSlot: 0 = include Active, 1 = Bench only; PickAmount: low bound
    pub n_opts: u8,           // PickOpt/PickAmount: count (PickAmount: hi = lo + n_opts - 1)
    pub pending: u16,         // PickCard with Dst::AttachChosen: card waiting for its recipient
    pub ctx_slot: u8,         // PickEnergy: which slot's attached cards (side<<4|slot)
    pub purpose: u8,          // what to do with the pick for engine-internal choices (F28: RetreatPay, GustTarget, …)
}
// registers (reset when a card / ability / attack / stadium action starts resolving)
pub sel: [u8; 4], pub n_sel: u8,      // slot codes chosen ("that Pokémon", "those Pokémon")
pub x: u8,                            // "for each card … in this way": count produced by the last counting op
pub ptypes: u16,                      // energy/Pokémon types picked so far (distinct-type searches)
pub hold: [u16; 4], pub n_hold: u8,   // cards held for ordered placement (Dst::Top/Bottom)
pub opts: [(u16, u8); 8],             // Opt payloads (copy-attack candidates, defender attacks, conditions)
pub resume: [Resume; 2], pub n_resume: u8,   // small stack: e.g. defender trigger choice inside an attack
```
The net size change is small, because the existing inline `CardFilter` (~110 B) leaves `Choice`.

**Zones:** `Src` is extended into `Zone8`:
- `Hand` (the actor's hand)
- `OppHand` (the actor's opponent's hand, revealed)
- `Prizes` (reserved)

Attached cards use `PickEnergy`. In the rest of this document, "`Src::Hand`", "`Src::Attached`" and "Cards/Slot/Opt choice" mean `PickCard{zone:Hand}`, `PickEnergy`, and `PickCard`/`PickSlot`/`PickOpt` respectively.

**`Dst` additions:**
- `Discard`
- `Top` (held, then placed after the shuffle in pick order: first pick on top)
- `Bottom`
- `OppBottom`
- `AttachChosen` (open a Slot sub-choice for the recipient, honoring the effect's `to` filter)
- `AttachSel` (attach to `sel[0]`)

**Actions:** add `Action::PickSlot(u8)` (code = side<<4 | slot; side 0 = actor) and `Action::PickOpt(u8)`.
`Pick(u16)` stays for cards. Attached cards and hand cards are also picked by card id: identical ids are equivalent.
`Action` stays 4 bytes and `Copy`.

**Action space for the future RL network: sequential single picks only, never combinatorial actions.**
- Every multi-card or multi-target decision is a sequence of single picks ended by `StopPick` (or by reaching `left == 0`):
  - "discard 2", "attach in any way you like", "6 targets", "move any number of counters".
- So the policy head needs only fixed-size outputs:
  - `Pick` over the pool's card ids (masked; ~1–2k ids);
  - `PickSlot` over 2×9 slots (= 18);
  - `PickOpt` over ≤ 8;
  - `StopPick`, plus the existing main-phase actions.
- Without this, e.g. "choose 2 of 7 bench targets" would be C(7,2), and Bellowing Thunder's "any subset of up to 16 energies" would be 2^16.
- The current choice context (`kind`, `zone`, `purpose`, `left`, `min`, `sel`, `x`) must be exposed in the observation encoding, so the network knows what it is choosing for.
- Sequential picks are also exactly what MCTS wants: one node per decision, branching ≤ ~20.
- Dedup by card id keeps equivalent picks merged.

**Semantics:**
- `legal()` for `Choose(q)`:
  - Cards: dedup by id as today, using `choice_ok`. `choice_ok` now also checks the alt filter, distinct types, and the caps of F11.
  - Slot: every candidate slot that passes the effect's `to` filter / `where` and isn't already in `sel` when `distinct`.
  - Opt: `0..n_opts`.
- `StopPick` is legal only when `picked >= min` or no candidate remains.
- Every op that opens a choice returns `true` from `apply_effect`; `run_effects` already records `Resume`.
  - `finish_choice` pops `resume`. If `n_resume == 0` and an attack is active (F17), it resumes the attack.
  - If the phase is Choose for an opponent-chooser effect, it resumes the original actor's list.
- `actor()` already follows `Phase::Choose(q)`, so the opponent's choices (Xerosic) just set `Choose(o)`.
- `midturn()` must early-return while an attack is active (`atk.active`), because KOs are processed in `after_attack`.
- **Determinize:**
  - Keep obs's deck order when `phase == Choose(obs)`, as today.
  - Additionally keep the opponent's hand when `choice.src == OppHand && actor == obs`.
  - Keep `known_top` / `known_bottom` cards of each player fixed (F11).

**Pecharunt ex Subjugating Chains** (the only card needing F10 alone):
`[{"op":"Require","cond":{"c":"BenchHas","n":1,"filter":{"type":"Darkness","not_name":"Pecharunt ex"}}},{"op":"SwitchOwn","filter":{"type":"Darkness","not_name":"Pecharunt ex"}},{"op":"OwnActiveStatus","status":"Poisoned"}]` with `"limit":"name"`.
`SwitchOwn{filter}` opens a Slot choice over the matching own Bench and then calls `swap_active`.

**Bots:**
- `heuristic_score(PickSlot/PickOpt)` returns `hint_*()+100` for the hinted move.
- `Pick` keeps today's scoring, plus `Src::Hand` discards scored by `pay_discard`'s value (lowest value is the best discard).
- Greedy/MCTS get choices for free.

**Tests:**
1. Determinism: a `PickSlot` round-trip with a fixed seed.
2. Invariant: `card_count(q)` stays 60 after each new Dst.
3. Pecharunt chooses a specific benched Darkness Pokémon (not the heuristic one) and it is Poisoned.
4. `StopPick` is illegal below `min`.

**Unblocks directly:** Pecharunt ex (56). Prerequisite for F11–F18, F24 and F25 (2,646 deck-slots).

---

### F11. [R2] Search v2 (M)

**New `Search` fields** (all optional):

| Field | Meaning |
|---|---|
| `alt: CardFilter` | a card also qualifies if it matches `alt` |
| `n_main`, `n_alt: u8` | per-pool caps (default `n`); `n` = total cap |
| `exclusive: bool` | after the first pick, only cards of the same pool (filter vs alt) qualify (Brock's) |
| `distinct_types: bool` | no two picks share a type (energy: provided type; Pokémon: ptype) |
| `distinct_from_prev: bool` | type ∉ `ptypes` from earlier picks in this resolution (Crispin) |
| `min: u8` | must pick ≥ min if possible |
| `rest: "Shuffle"\|"Bottom"\|"Discard"` | for `from: Top/Bottom`: what happens to unpicked looked-at cards (default Shuffle) |
| `dest` | gains `Top`, `Bottom`, `Discard`, `Attach` (+ `to: {filter, where}`) |

**Other ops:**
- `{"op":"HandToBottom","who":"Both"}`: each player shuffles their hand and puts it on the bottom of their deck. `OppHandBottomDraw` stays as is.
- `{"op":"CoinDraw","who":"Both","heads":6,"tails":3,"if_any":true}`: each player flips. With `if_any`, this only happens if either player put cards on the bottom.
- `{"op":"ReplacePrizes"}`: k = prizes; prizes are shuffled and put on the bottom; the top k of the deck become prizes.

**State:**
- `Player.known_top: u8` and `Player.known_bottom: u8`.
- Draw decrements `known_top`; any shuffle zeroes both; `Dst::Top` sets `known_top += k`; `rest:Bottom` and `Dst::Bottom` set `known_bottom`.
- `determinize(obs)` only re-deals obs's deck positions `[known_bottom, len-known_top)`.

**Exact encodings:**

| Card | Decks | Encoding |
|---|---|---|
| Crispin sv8pt5-105 | 440 | `[{"op":"Search","n":1,"filter":{"kind":"BasicEnergy"}},{"op":"Search","n":1,"filter":{"kind":"BasicEnergy"},"distinct_from_prev":true,"dest":"Attach","to":{}}]`. The player orders the picks freely, so this matches "put 1 into hand, attach the other". |
| Drakloak me2pt5-159 | 352 | `Search{from:"Top",look:2,n:1,min:1,rest:"Bottom"}` |
| Ciphermaniac's Codebreaking sv8pt5-104 | 139 | `Search{n:2,min:2,dest:"Top"}` |
| Brock's Scouting sv9-146 | 45 | `Search{n:2,filter:{"stage":0},alt:{"evolution":true},n_alt:1,exclusive:true}` |
| Celebi me1-12 | 36 | `Search{n:3,filter:{"kind":"Pokemon","type":"Grass"},alt:{"kind":"Stadium"}}`. This is an attack, so it needs F17 for the real choice (until then, auto). |
| Fighting Gong | 20 | `Search{n:1,filter:{"kind":"BasicEnergy","type":"Fighting"},alt:{"stage":0,"type":"Fighting"}}` |
| Explorer's Guidance | 7 | `Search{from:"Top",look:6,n:2,min:2,rest:"Discard"}` |
| Lucian | 4 | `[HandToBottom{who:Both}, CoinDraw{who:Both,heads:6,tails:3,if_any:true}]` |
| Drayton | 2 | `Search{from:"Top",look:7,n:2,n_main:1,filter:{"kind":"Pokemon"},alt:{"kind":"Trainer"},n_alt:1}` |
| Ethan's Adventure | 2 | `Search{n:3,filter:{"kind":"Pokemon","owner":"Ethan"},alt:{"kind":"BasicEnergy","type":"Fire"}}` |
| Redeemable Ticket | 2 | `[ReplacePrizes]` |
| Eevee sv6pt5-50 | 1 | `Search{n:3,filter:{"kind":"BasicEnergy"},distinct_types:true}`. Attack, so it needs F17. |
| Steven's Metagross ex | 1 | `Search{n:2,filter:{"kind":"BasicEnergy","types":["Psychic","Metal"]},distinct_types:true,dest:"Attach",to:{"filter":{"types":["Psychic","Metal"]}}}` (also F12) |

**Semantics notes:**
- Drakloak: if the deck has <2 cards, look at what's there.
- Ciphermaniac: if fewer than 2 cards are found, place what was found.
- The `ptypes` register is reset per card resolution.

**Bots:** `Dst::Top` order hint: put the pick with the highest `heuristic_score(Pick)` on top.

**Tests:**
- Drakloak: deck length unchanged −1, and the other card is at index 0 (bottom).
- Ciphermaniac: the next two draws are the picked cards in order, and `determinize` keeps them.
- Brock's: after picking an Evolution, no more picks.

**Unblocks (1051):**
- Crispin (440, also F12)
- Drakloak (352)
- Ciphermaniac's (139)
- Brock's (45)
- Celebi (36)
- Fighting Gong (20)
- Explorer's Guidance (7)
- Lucian (4)
- Drayton (2)
- Ethan's Adventure (2)
- Redeemable Ticket (2)
- Eevee sv6pt5-50 (1)
- Steven's Metagross ex (1)

---

### F12. [R2] Attach v2: energy acceleration with chosen, filtered recipients (M)

**JSON (one op replaces `AccelFromDeck`/`AccelFromDiscard`/`AttachFromHand`; the old ops become sugar):**
```json
{"op":"Attach","from":"Deck|Discard|Hand","n":2,"filter":{"kind":"BasicEnergy","type":"Darkness"},
 "to":{"filter":{"type":"Darkness"},"where":"Any|Bench|Active|Self"},
 "one_target":false, "distinct_targets":false, "per_x":0}
```

**Semantics:**
- `one_target`: first a Slot choice for the recipient (sets `sel[0]`), then Cards with `Dst::AttachSel`, up to n.
- Otherwise: Cards with `Dst::AttachChosen`. After each pick, a Slot sub-choice with the `to` filter.
- `distinct_targets` (Janine's): each recipient at most once; n counts recipients.
- `per_x: k` means n = k·X (Kaleidowaltz).
- Afterwards, `x` = number attached and `sel` = recipients.
- `to.where:"Self"` = the ability/attack's own Pokémon; no choice.

**Follow-up ops reading Sel:**
- `{"op":"Heal","amount":30,"target":"Sel"}`
- `{"op":"PlaceOwnCounters","n":2,"target":"Sel"}`
- `SkipUnless SelHasActive`, followed by `OwnActiveStatus`

**Exact encodings:**

| Card | Decks | Encoding |
|---|---|---|
| Rosa's Encouragement | 162 | `[Require MorePrizesThanOpp, Attach{from:Discard,n:2,filter:{kind:BasicEnergy},to:{filter:{stage:2}},one_target:true}]` |
| N's PP Up | 35 | `Attach{from:Discard,n:1,filter:{kind:BasicEnergy},to:{where:Bench,filter:{owner:"N"}}}` |
| Hydrapple ex Ripening Charge | 33 | `[Attach{from:Hand,n:1,filter:{kind:BasicEnergy,type:Grass},to:{}}, SkipUnless XGe1 n1, Heal{30,target:Sel}]` |
| Marnie's Grimmsnarl ex Punk Up (OnEvolve) | 27 | `Attach{from:Deck,n:5,filter:{kind:BasicEnergy,type:Darkness},to:{filter:{owner:"Marnie"}}}` |
| Janine's Secret Art | 15 | `[Attach{from:Deck,n:2,filter:{kind:BasicEnergy,type:Darkness},to:{filter:{type:Darkness}},distinct_targets:true}, SkipUnless SelHasActive n1, OwnActiveStatus Poisoned]` |
| TR Spidops Charging Up | 10 | `Attach{from:Discard,n:1,filter:{kind:BasicEnergy},to:{where:Self}}` |
| Smoochum (attack, F17) | 9 | `Attach{from:Deck,n:2,filter:{kind:BasicEnergy,type:Psychic},to:{where:Bench},one_target:true}` |
| Toxtricity | 7 | `[Attach{from:Deck,n:1,filter:{kind:BasicEnergy,type:Darkness},to:{where:Bench,filter:{type:Darkness}}}, SkipUnless XGe1 n1, PlaceOwnCounters{2,Sel}]` |
| Barbaracle | 3 | `Attach{from:Hand,n:1,filter:{kind:BasicEnergy,type:Fighting},to:{filter:{type:Fighting}}}` |
| Flareon ex (attack) | 2 | `Attach{from:Deck,n:2,filter:{kind:BasicEnergy},to:{},one_target:true}` |
| Philippe | 2 | `Attach{from:Discard,n:2,filter:{kind:BasicEnergy,type:Metal},to:{filter:{type:Metal}},one_target:true}` |
| Mega Audino ex (attack) | 1 | `[CoinCount{flips:3}, Attach{from:Deck,per_x:2,filter:{kind:BasicEnergy},to:{}}]`. `CoinCount` sets X = heads. |
| Crispin, Steven's Metagross ex | — | see F11 |

**Hooks:** `apply_effect`. The shared helper `attach_energy` also enforces the F21 attach restriction.

**Bots:** the hint is `accel_target` (generalized to honor the `to` filter); `one_target` uses the best recipient for the first card.

**Tests:**
- Rosa's cannot target a Basic.
- Janine's poisons only when the Active received energy.
- Toxtricity places 20 on the recipient.

**Unblocks (747):**
- Crispin (440, also F11)
- Rosa's Encouragement (162)
- N's PP Up (35)
- Hydrapple ex (33)
- Marnie's Grimmsnarl ex (27)
- Janine's Secret Art (15)
- TR Spidops (10)
- Smoochum (9)
- Toxtricity (7)
- Barbaracle (3)
- Flareon ex (2)
- Philippe (2)
- Mega Audino ex (1)
- Steven's Metagross ex (1)

---

### F13. [R2] Hand choices (M)

**JSON:**
- `{"op":"DiscardFromHand","n":1,"filter":{…},"min":1,"upto":false}`. Existing op, now a real choice (`Src::Hand`, `Dst::Discard`); sets X.
- Trainer field `"discard": n` becomes a real choice too: `play_trainer` opens the choice before running the effects (`Resume` idx 0).
- `{"op":"OppDiscardTo","n":3}`: chooser = opponent (`Phase::Choose(o)`).
- `{"op":"BothDiscardTo","n":5}`: opponent first, then me.
- `{"op":"OppDiscardFromHand","n":1}`: opponent chooses 1.
- `{"op":"OppHandPick","n":2,"filter":{"kind":"Item"},"upto":true,"dest":"Discard"|"OppBottom"}`: I choose from the opponent's revealed hand.
- `{"op":"DrawX","per":3}`: draw per·X.
- `{"op":"DrawUntilInPlay","filter":{"type":"Psychic"}}`: draw until hand size = count of my matching Pokémon in play.
- Hand → deck top: `Search{from:"Hand",n:1,min:1,dest:"Top"}`.

**Exact encodings:**

| Card | Decks | Encoding |
|---|---|---|
| Xerosic's Machinations | 52 | `[OppDiscardTo{3}]` |
| N's Zoroark ex Trade | 45 | `[Require HandHas{1,{}}, DiscardFromHand{n:1,min:1}, Draw 2]` (plus F25 for Night Joker) |
| Eri | 34 | `[OppHandPick{n:2,filter:{kind:Item},upto:true,dest:Discard}]` |
| Academy at Night action | 30 | F16 + `Search{from:Hand,n:1,min:1,dest:Top}` |
| Gwynn | 28 | `[Require HandHas{1,{kind:Pokemon,rule_box:false}}, DiscardFromHand{n:2,min:1,upto:true,filter:{kind:Pokemon,rule_box:false}}, DrawX{per:3}]` |
| Mega Absol ex Claw of Darkness (attack) | 20 | `OppHandPick{n:1,dest:Discard}` |
| Prism Tower action | 17 | `[Require HandHas{2,{}}, DiscardFromHand{n:2,min:2}, Draw 1]` |
| TR Honchkrow Rocket Feathers (pass 0) | 13 | `[DiscardFromHand{n:60,upto:true,filter:{kind:Supporter,owner:"Team Rocket"}}, PerX{per:60}]` |
| TR Porygon Hacking | 13 | `[DiscardFromHand{n:1,min:1}, SkipUnless XGe1 n1, OppDiscardFromHand{1}]` |
| Morty's Conviction | 7 | `discard:1` (real choice) + `PerOppBench` draw. The count is capped by bench size, so it becomes up to 8 with F27. |
| N's Purrloin | 4 | `OppHandPick{n:1,dest:OppBottom}` |
| Hand Trimmer | 4 | `BothDiscardTo{5}` |
| Naveen | 3 | `[Require MyDeckGe1, DiscardFromHand{n:60,upto:true,min_to_draw:5}, DrawUntil 5]`. `min_to_draw` forces enough discards that at least 1 card can be drawn ("if you can't draw, you can't use this card"). Legality: hand−1 < 5 or ≥1 discard possible. |
| Iris's Fighting Spirit | 1 | `discard:1` (real) + DrawUntil 6 |
| Mystery Garden action | 1 | `[Require HandHas{1,{kind:Energy}}, DiscardFromHand{n:1,min:1,filter:{kind:Energy}}, DrawUntilInPlay{type:Psychic}]` |

`PerX{per}` is a pass-0 damage scaler: dmg += per·X.

**Hooks:**
- `pay_discard` becomes `hint_discard` (bot hint only).
- `OppDiscardTo` random removal → choice.
- Determinize rule (F10).

**Bots:**
- Opponent-chooser decisions run with the opponent as actor, so MCTS for that seat uses its own determinization.
- Hint for opponent self-discard: discard lowest `hint_discard` value.

**Tests:**
- Xerosic: the opponent's 3 kept cards are the ones it chose.
- Gwynn draws 6 after 2 discards.
- Ultra Ball (`discard:2`) now offers the player-chosen discards.

**Unblocks (167):**
- Eri (34)
- Academy at Night (30)
- Gwynn (28)
- Mega Absol ex (20)
- Prism Tower (17)
- TR Honchkrow (13)
- TR Porygon (13)
- N's Purrloin (4)
- Hand Trimmer (4)
- Naveen (3)
- Mystery Garden (1)

These cards are made exact already by the R1 conversion in F28, because the mechanism lives there; their encodings are listed in the table above:
- Xerosic's Machinations (52)
- N's Zoroark ex Trade (45)
- Morty's (7)
- Iris's Fighting Spirit (1)

---

### F14. [R2] Chosen energy discard / move (M)

**JSON:**
```json
{"op":"DiscardEnergy","who":"Self|OwnAny|OwnBench|Target|Sel","n":3,"filter":{"type":"Metal"},
 "min":0,"upto":true,"all":false,"dest":"Discard|Deck|Hand"}
{"op":"MoveEnergy","from":"OwnOther|Self|OwnBench|OwnAny|OppAny","to":"Self|OwnBench|OwnActive|OwnAny|OppOther",
 "n":2,"filter":{"kind":"Energy"},"upto":true}
```

**Semantics:**
- Each unit is: choose the holder slot (Slot choice, skipped if only one), then the card (`Src::Attached`), then for Move the recipient slot.
- `upto` allows `StopPick`; `min` enforces mandatory picks.
- `all:true` takes every matching card with no choice.
- `dest:Deck` shuffles.
- X = cards moved/discarded, counted in **cards** (not energy units).
- In attacks, these are pass-0 ops when followed by a damage scaler (`PerX`), and pass-1 otherwise. The F17 classifier uses the presence of a later `PerX`.
- The legacy `DiscardSelfEnergy{n}` maps to `DiscardEnergy{who:Self,n,min:n}` (player picks which). `MoveBasicEnergy` maps to `MoveEnergy{from:OwnOther,to:Target,n:1,filter:{kind:BasicEnergy}}`.

**Exact encodings:**

| Card | Decks | Encoding |
|---|---|---|
| Wellspring Mask Ogerpon ex Torrential Pump | 92 | `[Optional{n:2}, DiscardEnergy{who:Self,n:3,min:3,dest:Deck}, Snipe{amount:120}]`. `Optional` (F17) is offered only if 3 cards can be shuffled. F28 makes the Snipe target chosen. |
| Iron Leaves ex Rapid Vernier (OnBench) | 65 | `[Optional{n:2}, SwitchSelfIn, MoveEnergy{from:OwnOther,to:Self,n:60,upto:true,filter:{kind:Energy}}]` |
| Raging Bolt ex Bellowing Thunder | 63 | `[DiscardEnergy{who:OwnAny,n:60,upto:true,filter:{kind:BasicEnergy}}, PerX{per:70}]`, damage 0 |
| Metagross Metallic Hammer | 33 | `[Optional{n:2}, DiscardEnergy{who:Self,n:3,min:3,filter:{type:Metal}}, BonusDamage 150]` |
| TR Mewtwo ex Erasure Ball | 10 | `[DiscardEnergy{who:OwnBench,n:2,upto:true}, PerX{per:60}]` + passive `CantAttackUnless{InPlayHas{4,{owner:"Team Rocket"}}}` |
| Elgyem Slight Shift | 9 | `MoveEnergy{from:OppAny,to:OppOther,n:1}` (chooser = attacker) |
| Super Potion | 5 | `[Heal{60} (sets X=healed>0), SkipUnless XGe1 n1, DiscardEnergy{who:Target,n:1,min:1}]` |
| Mega Skarmory ex Sonic Ripper | 4 | `[DiscardEnergy{who:Self,all:true,dest:Deck}, DamageAny 220]` |
| Iron Thorns ex Volt Cyclone | 3 | `MoveEnergy{from:Self,to:OwnBench,n:1,min:1}` |
| Mega Venusaur ex Solar Transfer | 3 | `MoveEnergy{from:OwnAny,to:OwnAny,n:1,filter:{kind:BasicEnergy,type:Grass}}`, `"limit":"unlimited"` |
| N's Plan | 3 | `MoveEnergy{from:OwnBench,to:OwnActive,n:2,upto:true}` |
| Heatran Steel Burst | 1 | `[DiscardEnergy{who:Self,all:true,filter:{type:Metal}}, PerX{per:50}]` |
| Mega Diancie ex Garland Ray | 1 | `[DiscardEnergy{who:Self,n:2,upto:true,filter:{kind:Energy}}, PerX{per:120}]` |
| Mega Greninja ex Ninja Spinner | 1 | `[Optional{n:2}, DiscardEnergy{who:Self,n:1,min:1,filter:{type:Water},dest:Hand}, BonusDamage 80]` |

Also `SwitchSelfIn`: the ability's Pokémon becomes Active (`swap_active`).

**Bots:**
- X-count discards hint: the smallest X that KOs the Defending Pokémon, else the maximum. This is better than today.
- Optional hint: yes.

**Tests:**
- Bellowing Thunder with 2 Basic on the Active and 1 on the Bench lets X=3; Special Energy is not offered.
- Torrential Pump returns 3 cards to the deck (deck +3).

**Unblocks (293):**
- Ogerpon ex (92, also F17/F28)
- Iron Leaves ex (65)
- Raging Bolt ex (63)
- Metagross (33)
- TR Mewtwo ex (10)
- Elgyem (9)
- Super Potion (5)
- Mega Skarmory ex (4)
- Iron Thorns ex (3)
- Mega Venusaur ex (3)
- N's Plan (3)
- Heatran (1)
- Mega Diancie ex (1)
- Mega Greninja ex (1)

---

### F15. [R2] Trainer modes, second targets, target restrictions, tool removal, swaps (M)

**Modes.** Trainer field `"modes": [[effects…],[effects…]]` builds `CardDef.modes: Vec<Vec<Effect>>`.
- `Action::Trainer(h, t)` packs `t = target | (mode << 5)`.
- `trainer_targets` iterates modes, each with its own inferred target.
- Kieran: `"modes": [[{"op":"Switch"}], [{"op":"TurnBonus","amount":30,"vs_ex":true}]]`.

**Second targets (real choices):**
- Prime Catcher: `[Gust, SwitchOwn{}]`, where `SwitchOwn` opens the own-Bench Slot choice. This replaces the `GustAndSwitch` heuristic.
- Team Rocket's Giovanni: `target_filter:{owner:"Team Rocket"}`, effects `[Require ActiveMatch{owner:"Team Rocket"}, Switch, GustChoose]`. `GustChoose` = a Slot choice on the opponent's Bench.

**Target restrictions:**
- New trainer fields `"target_where":"Active"`, `"target_min_energy":3` and `"opp_target_filter":{…}`.
- Jumbo Ice Cream: Active with ≥3 energy, damaged.
- Cook: Active, damaged.
- Lumiose Galette: Active, damaged or with a condition. Effects `[Heal 20, CureOne]`.
- Lisia's Appeal: `opp_target_filter:{stage:0}`, effects `[Gust, OppStatus Confused]`.

**Tool removal:**
- `{"op":"DiscardTools","n":2,"upto":true,"sides":"Both"}` (Tool Scrapper): Slot choice over Pokémon with a tool, both sides.
- `{"op":"DiscardTargetTool"}` (Ruffian): target opp Pokémon with a tool or Special Energy; effects `[DiscardTargetTool, OppEnergyDiscard{special_only:true}]`. Each part applies if possible.

**Pokémon movement:**
- `{"op":"ToHand","target":"Own"}` (Scoop Up Cyclone; `Target::OwnAny`). Uses `remove_from_play(to_hand)`; an Active removal triggers a promote via `midturn`.
- `{"op":"ShuffleOwnBench"}` (Chimecho, attack: Slot choice).
- `{"op":"SwapFromDiscard","filter":{"stage":0}}` (Transformation Tome). The trainer needs `"play_pair":true`: legal only with another copy in hand, and both copies go to discard. Choose the own in-play Basic (`depth==1`, target) and a Basic from discard (Cards). Swap `stack[0]`, keep everything else, and put the old card in discard.
- `{"op":"SwapFromDeck","filter":{"kind":"Pokemon"}}` (Ditto: `[Flip, SkipUnless Heads n1, SwapFromDeck]`). The chosen deck card replaces the whole stack (`depth=1`); Ditto goes to the deck, then shuffle.

**Bots:** modes give separate actions, so greedy compares them directly. The heuristic picks the mode with the existing per-effect score.

**Tests:**
- Kieran exposes 2 + n_bench actions.
- Prime Catcher's own switch is player-chosen.
- Transformation Tome is illegal with one copy.

**Unblocks (146):** Prime Catcher (40) is made exact earlier, in R1 by F28 (the `GustAndSwitch` own-switch becomes a player choice). The rest:
- Kieran (42)
- Tool Scrapper (30)
- Jumbo Ice Cream (27)
- Giovanni (23)
- Transformation Tome (8)
- Lisia's Appeal (4)
- Ditto (3)
- Ruffian (3)
- Scoop Up Cyclone (3)
- Chimecho (1)
- Cook (1)
- Lumiose Galette (1)

---

### F16. [R2] Stadium once-per-turn actions (M)

**JSON:** stadium field `"action": [effects…]`. `Require` conditions in the list decide availability.

**State:** `Player.stadium_used: bool`, reset in `begin_turn`. `Resume.list = 5` = stadium action list.

**Action:** `Action::StadiumAct`.
- Legal when: phase Main, a stadium is in play (either owner), `!stadium_used`, Requires hold, and not item-locked (stadium actions are not Items).
- Step: set `stadium_used`, then `run_effects(pool, p, stadium, 5, 0, 0)`.

**New op `EndTurn`:** sets `Game.end_turn_pending`. At the end of `step`, after `midturn`, if the flag is set and phase == Main, clear it and call `checkup`.

**Exact encodings:**

| Stadium | Decks | Action effects |
|---|---|---|
| Team Rocket's Factory | 40 | `[Require PlayedSupporter{owner:"Team Rocket"}, Draw 2]` |
| Academy at Night | 30 | `[Require HandHas{1,{}}, Search{from:Hand,n:1,min:1,dest:Top}]` |
| Prism Tower | 17 | `[Require HandHas{2,{}}, DiscardFromHand{n:2,min:2}, Draw 1]` |
| Lumiose City | 15 | `[Search{n:1,filter:{stage:0},dest:Bench}, EndTurn]`. The turn ends even if nothing is found. Require bench space. |
| Grand Tree | 5 | `[EvolveFromDeck{target:Choose,filter:{stage:1},chain:true}]` (F26) |
| Community Center | 3 | `[Require PlayedSupporter{}, HealAll 10]` |
| Spikemuth Gym | 2 | `[Search{n:1,filter:{kind:Pokemon,owner:"Marnie"}}]` |
| Mystery Garden | 1 | `[Require HandHas{1,{kind:Energy}}, DiscardFromHand{n:1,min:1,filter:{kind:Energy}}, DrawUntilInPlay{type:Psychic}]` |
| Surfing Beach | 1 | `[Require ActiveMatch{type:Water}, Require BenchHas{1,{type:Water}}, SwitchOwn{filter:{type:Water}}]` |

**Bots:** `heuristic_score(StadiumAct)`:
- draw stadiums 30;
- Academy 5 (only if the hand has a dead card);
- Lumiose City only if a bench slot is free and nothing else is playable;
- Grand Tree 90.

**Test:**
- TR Factory is not offered before a TR Supporter is played, and it is offered once after.
- Lumiose City ends the turn (`cur` flips).

**Unblocks (114):** TR Factory (40, also F03), Academy at Night (30), Prism Tower (17), Lumiose City (15), Grand Tree (5, also F26), Community Center (3), Spikemuth Gym (2), Mystery Garden (1), Surfing Beach (1).

---------------------------------------------------------------------------------------------------

## 3. Attack pipeline (rounds per heading)

### 3.0 Canonical damage function (shared by F18, F19, F09, F08 and F24)

```rust
fn attack_damage(&self, pool, p, atk_card, base: i32, q: usize, s: usize, flags: AtkFlags) -> u16
fn deal_attack_damage(&mut self, pool, p, q, s, amount: u16)   // applies survive clamp, sets atk_hit_turn, queues on-damaged
```

The rules-ordered pipeline for one target:
1. Base damage plus pass-0 scalers. This is the attack's own text, including `PerX`.
2. The attacker's "+N before W/R": `ToolDamage`, `TurnBonus`, `PassiveBoost` (incl. `self_only` / `vs`), F09 `StadiumBoost`, then minus the attacker's own `weaken_amt` (WeakenDefender on it). These apply **only to the opponent's Active**, per the card texts.
3. Weakness ×2 using `weakness_of` (F04), unless `no_weak`, or the target is Benched.
4. Resistance −30, unless `no_res`, or the target is Benched.
5. If `!ignore_fx` (and, for multi-target with `ignore_fx_all`, also for Bench):
   - the defender's "−N after W/R": `ReduceDamageNext`, `PassiveReduce`, `PassiveReduceAll`, F09 `ToolReduce` / `TeamReduceNext`;
   - prevention: F19 shields, `PassiveImmune`, bench shields, F09 coin prevent.
6. Clamp ≥ 0.

`deal_attack_damage` then:
- applies the F08 survive clamp;
- adds the damage;
- sets `atk_hit_turn`;
- pushes an on-damaged record (F24) if amount > 0.

Today's main hit, `Snipe`, `SpreadBench` and `DamageAny` all call this pair. That removes the duplicated W/R code in `DamageAny`.

---

### F17. [R1] Pausable attacks (L)

**State:**
```rust
pub struct AttackCtx {
    pub active: bool, pub card: u16, pub atk: u8,   // AttackDef source (attacker, or copied card — F25)
    pub pass: u8, pub idx: u8,                      // where to resume
    pub dmg: i16, pub flags: u8,                    // NO_WEAK NO_RES IGNORE_FX FAIL REDIRECT
    pub on: u32,                                    // SkipUnless mask (32 effects max, as today)
    pub target: u8,                                 // main damage target (ToTarget), default Active
    pub uid: u8,                                    // attacker's Slot.uid (F22)
    pub boomer: [u16; 2],                           // F23
    pub pend: [u8; 4], pub n_pend: u8,              // F24 on-damaged queue (side<<4|slot, with ko bit)
}
```
This is about 24 bytes, stored in `Game.atk`.

**Restructure `do_attack`:**
- `do_attack(i)` does the confusion check and fills the ctx. It also records the F03 `last_atk_*` fields, resets the registers, then calls `attack_run()`.
- `attack_run()` loops:
  - **pass 0:** process effects in order. `SkipUnless`/`SkipIf` are evaluated *lazily in order*, so `Flip` before `SkipUnless Heads` works. Pass-0 ops are: all damage scalers/flags, `Flip`, `CoinCount`, `Optional`, `FailUnless`, `ToTarget`/`DamageMulti` target selection, and X-producing ops followed by `PerX`. They accumulate `dmg`.
    - If an op opens a choice: save `idx`, return.
  - After pass 0, if `!fail`: `deal_main_damage()`. In R1 this wraps today's inline damage code; the §3.0 refactor lands in R3.
  - **pass 1:** side effects in order, the same pause/resume.
  - **finish:** the F24 queue, F23 boomerang, then `after_attack()`.
- `finish_choice()`: when the resume stack is empty and `atk.active`, call `attack_run()`.
- `auto_search` is deleted: `Search` in attacks opens a normal choice (the real choice also fixes Celebi, Dwebble, Banette, Shinobi Blade…).

**`Optional{n}` op:**
- Opens `Opt` with 2 options. `PickOpt(0)` = decline, which marks the next n effects off. `PickOpt(1)` = accept.
- The engine pre-checks feasibility: if the following op can't be paid (e.g. fewer than 3 energy), it auto-declines with no decision.

**Hooks:**
- `step(Attack)`.
- `finish_choice`.
- `midturn` early-out while `atk.active`.
- `legal()` is unchanged: during the pause the phase is `Choose(q)`.

**Bots:** `attack_estimate` must treat `Optional` as accepted and `PerX` as the max X. Greedy evaluates `Attack(i)`, then the heuristic resolves the in-attack choices.

**Tests:**
1. An attack with `Search` pauses, `Pick` → `after_attack` runs exactly once, and KOs are processed after the search.
2. `Flip`/`SkipUnless Heads` ordering.
3. A deterministic replay of the same action sequence gives an identical game hash.

**Unblocks (322 direct; prerequisite for 228 more):**
- Wellspring Ogerpon ex (92)
- Raging Bolt ex (63)
- Metagross (33)
- Dwebble (26)
- Mega Absol ex (20)
- TR Honchkrow (13)
- TR Murkrow (13)
- TR Porygon (13)
- TR Mewtwo ex (10)
- Elgyem (9)
- Smoochum (9)
- Greninja ex (4)
- N's Purrloin (4)
- Ditto (3)
- Iron Thorns ex (3)
- Flareon ex (2)
- Chimecho (1)
- Eevee sv6pt5-50 (1)
- Mega Audino ex (1)
- Mega Diancie ex (1)
- Mega Greninja ex (1)

---

### F18. [R3] Multi-target damage, filtered/scaled targets, counter movement (L)

Single-target choice for `DamageAny` and `Snipe` already became a player decision in R1 (F28). F18 adds target *filters*, damage scaled per target, multiple distinct or repeated targets, and counter movement.

**JSON:**
```json
{"op":"DamageAny","amount":100,"where":"Any","filter":{}}          // F28 made it a real choice; F18 adds where/filter
{"op":"Snipe","amount":120,"filter":{"ex":true}}                    // real choice; filter optional (Zeraora)
{"op":"ToTarget","where":"Any|Bench","per_target_counter":0}        // the attack's computed damage goes to a chosen opp Pokémon
{"op":"DamageMulti","targets":3,"amount":110,"where":"Any","distinct":true,"ignore_wr":false,"ignore_fx_all":false}
{"op":"MultiplyCounters","targets":2,"factor":4}
{"op":"ShuffleOppBench","targets":2}
{"op":"MoveCountersChoose","from":"OwnBench|OppAny","to":"OppActive|OppAny|OppOther","all":true,"from_filter":{…}}
{"op":"Heal","amount":40,"target":"Choose"}                          // attack heal on a chosen own Pokémon
```

**Semantics:**
- Targets are picked in pass 0 into `sel`. The damage of each is computed by §3.0 for its own slot: W/R only for the Active, unless `ignore_wr`.
- `DamageMulti` with `distinct:false` (Arboliva) allows repeats. The damage per target is the sum of hits, and W/R is ignored by the text.
- `ignore_fx_all` (Iron Crown "or by any effects on those Pokémon") skips step 5 for every target.
- Bench-protected slots (Tera, shields) are not legal targets of *damage* ops, but are legal for counter ops (subject to F19).
- `per_target_counter` (TR Sneasel): damage = per × the target's counters.
- `MoveCountersChoose` with `all:false` (Alakazam) moves 1 counter per (source pick, destination pick) until `StopPick`. It checks the F06 Patrat lock.

**Exact encodings:**
- Kyurem Trifrost: `[DiscardEnergy{who:Self,all:true}, DamageMulti{targets:3,amount:110,distinct:true}]`, damage 0.
- Iron Crown Twin Shotels: `DamageMulti{targets:2,amount:50,distinct:true,ignore_wr:true,ignore_fx_all:true}`.
- Greninja ex Mirage Barrage: `[DiscardEnergy{who:Self,n:2,min:2}, DamageMulti{targets:2,amount:120,distinct:true}]`.
- Arboliva ex Oil Salvo: `DamageMulti{targets:6,amount:20,distinct:false,ignore_wr:true}`.
- Raging Bolt sv7-111: `[PerEnergy{per:30}, ToTarget{where:Any}]`.
- Genesect me2-8: `[PerEnergy{per:20,etype:Grass}, ToTarget{}]`.
- TR Sneasel: `ToTarget{where:Bench,per_target_counter:20}`.
- Zeraora: `[DiscardEnergy{who:Self,all:true}, Snipe{amount:210,filter:{ex:true}}]`.
- Dolliv Nutrients: `Heal{40,target:Choose}`.
- Spiritomb Spiritual End: `[SkipUnless DiscardHas{13,{ability:"Hide 'n' Sneak"}} n1, MultiplyCounters{2,4}]`.
- Sylveon ex Angelite: `[RequireNot UsedAttackLastTurn{name:"Angelite"}, ShuffleOppBench{2}]`.
- TR Wobbuffet Rocket Mirror: `MoveCountersChoose{from:OwnBench,from_filter:{owner:"Team Rocket"},to:OppActive,all:true}`.
- Cofagrigus rsv10pt5-40: `MoveCountersChoose{from:OwnBench,to:OppAny,all:true}`.
- Alakazam Strange Hacking: `[Status Confused, MoveCountersChoose{from:OppAny,to:OppOther,all:false}]`.
- Cofagrigus sv8-83: F03 `CountersEach{both}`.

**Bots:** hints are `best_target` / `distribute` (multi-target: greedy assignment KO-first, one target at a time).

**Tests:**
- Kyurem cannot pick the same Bench twice.
- Twin Shotels ignores `ReduceDamageNext` on a Benched target.
- Arboliva can pick the same Pokémon 6 times for 120.

**Unblocks (106):** Wellspring Mask Ogerpon ex's chosen Snipe target is covered by F28.
- Kyurem (31)
- Iron Crown ex (17)
- Zeraora (11)
- Arboliva ex (8)
- Dolliv (8)
- Alakazam (6)
- Spiritomb (5)
- Greninja ex (4)
- Raging Bolt sv7 (4)
- TR Wobbuffet (3)
- Cofagrigus rsv10pt5-40 (2)
- Genesect me2-8 (2)
- Sylveon ex (2)
- TR Sneasel (2)
- Cofagrigus sv8-83 (1)


---

### F19. [R3] Effect immunity and conditional shields (L)

**JSON:**
```json
// attack-granted, on this Pokémon, during opponent's next turn
{"op":"Shield","damage":true,"effects":true,"attacker":{"stage":0,"not_type":"Colorless"},"coin":false}
// trainer-granted on the chosen own Pokémon (Acerola's Mischief), target own any
{"op":"ShieldTarget","damage":true,"effects":true,"attacker":{"ex":true}}
// passives
{"op":"PassivePreventEffects","from":["Attacks","Abilities"],"attacker":{}}            // Hide 'n' Sneak
{"op":"PassivePreventEffects","from":["Attacks"],"attacker":{"tera":true}}            // Milotic (+ PassiveImmune tera, any position)
{"op":"PassivePreventEffectsAll","filter":{"stage":0,"owner":"Team Rocket"}}          // Repelling Veil (my matching Pokémon)
{"op":"PassiveBenchShield","damage":true,"effects":true,"filter":{}}                  // Rabsca (generalized existing op)
// energy field
"prevent_effects": {"holder":{"type":"Fighting"}}                                     // Rocky Fighting; Mist = {}
// stadium
{"op":"NoBenchCounters"}                                                              // Battle Cage
```
`CoinProtect`/`Protect` become sugar: `Shield{damage:true,effects:<printed>,coin}`. Dig and Splashing Dodge use `effects:true`.

**State:** replace `protect_turn` with `Slot.shield_turn: u16`, `shield_flags: u8` and `shield_ref: EffRef` (for the attacker filter). That is +5 bytes.

**Semantics:**
- `fn fx_blocked(&self, pool, by: usize /*source player*/, kind: FxKind /*Attack|Ability*/, src_card: u16, q, s) -> bool`
- `fn dmg_blocked(... )`: the damage counterpart, used at §3.0 step 5.
- Effects of attacks that must consult `fx_blocked` before touching opponent slot (q,s):
  - Status/CoinStatus;
  - Defending/attached energy discard or move;
  - every counter placement (`PlaceCounters`, `DistributeCounters`, `CountersEach`, `CountersPerHand`, `MultiplyCounters`, MoveCounters destination);
  - `KnockOut`;
  - `OppSwitchOut` and Gust-by-attack (the target can't be moved);
  - `OppNoRetreat`, `WeakenDefender`, `LockDefenderAttack`, `DefenderCostUp`;
  - `ShuffleOppBench`.
- Abilities (`kind=Ability`, `run_effects` with list==1) consult it for counters and gusts done to that Pokémon.
- `NoBenchCounters` blocks only counter placement on Benched Pokémon by the opponent's attacks/abilities.
- `IgnoreEffects` attacks skip shields and passives on the opponent's Active only (step 5).
- `distribute`/`best_target` hints skip blocked slots.
- `Shield` is set with `turn+1`. It is cleared by `clear_attack_effects` (F06).

**Bots:** `attack_estimate` = 0 vs a shielded Active (as with `protect_turn` today).

**Tests:**
- Mist Energy holder: Confusion attack → no status.
- Hide 'n' Sneak Pokémon on the Bench can't be gusted by an attack, and can't be hit by Phantom Dive counters.
- Battle Cage blocks Bench counters but not Snipe damage.
- Acerola protects only from ex attackers.

**Unblocks (283):**
- Dunsparce (65)
- Mist Energy (44)
- Battle Cage (43)
- Rabsca (33)
- TR Articuno (24)
- Rocky Fighting Energy (16)
- Banette (11)
- Shuppet (11)
- Poltchageist (10)
- Sinistcha (10)
- Acerola's Mischief (6)
- Terapagos ex (4)
- Dipplin sv7-13 (2)
- Empoleon ex (2)
- Hop's Phantump (1)
- Milotic ex (1)

---

### F09. [R3] Passive damage / HP modifiers (M)

**JSON:**

| Card | Encoding |
|---|---|
| Iron Crown ex Cobalt Command | `PassiveBoost{amount:20,filter:{future:true,not_name:"Iron Crown ex"}}` (needs only F03 filter fields) |
| Galvantula Compound Eyes | `PassiveBoost{amount:50,self_only:true,vs:{has_ability:true}}`. Remove the per-attack hack. |
| Okidogi Adrena-Power | ability `[Require SelfHasEnergy Darkness, PassiveBoost{amount:100,self_only:true}, PassiveHp{amount:100}]` |
| Postwick | stadium `StadiumBoost{amount:30,filter:{owner:"Hop"}}` (both players) |
| Sacred Charm | tool `ToolReduce{amount:30,vs:{has_ability:true}}` |
| Payapa Berry | tool `ToolReduce{amount:60,vs:{type:Psychic},discard_after:true}` |
| Iron Defender | `TeamReduceNext{amount:30,filter:{type:Metal}}` |
| Cynthia's Power Weight | `ToolHp{amount:70,holder:{owner:"Cynthia"}}` |
| Fezandipiti Adrena-Pheromone | ability `[Require SelfHasEnergy Darkness, PassiveCoinPrevent]` |

**State:**
- `Player.team_red_turn: u16`, `team_red_amt: u8`, `team_red_ref: EffRef`.
- `Slot.hp_bonus: i16` cache. Recomputed by `refresh_hp(q)` when a tool/energy/stadium/Pokémon changes or a passive toggles. Hook it with the F21 `recount_all` triggers. `hp()` = card hp + `hp_bonus` + the stadium term.

**Semantics:** see the §3.0 steps.
- `PassiveHp` / energy HP are evaluated through `passive_on` for the holder slot.
- `discard_after` moves the tool to discard after the reduction applies.

**Bots:** `attack_estimate` / `max_hp` read the same functions.

**Tests:**
- Okidogi with Darkness Energy: HP 230 and Good Punch 170. Without Darkness: 130 / 70.
- Payapa Berry is discarded after one Psychic hit.

**Unblocks (44):**
- Iron Crown ex (17, also F18)
- Galvantula (7)
- Cynthia's Power Weight (7)
- Okidogi (6)
- Postwick (2)
- Sacred Charm (2)
- Fezandipiti (1)
- Iron Defender (1)
- Payapa Berry (1)

---

### F08. [R3] Survive-a-KO (S)

**JSON:**
- `{"op":"PassiveSurvive","coin":true}` (Annihilape me5-41 Durable Body).
- `{"op":"PassiveSurvive","full_hp_only":true}` (Pikachu ex Resolute Heart).
- Tool field `"survive":{"full_hp_only":true,"discard_after":true}` (Survival Brace).

**Semantics:** inside `deal_attack_damage`, when `damage_before + amount >= hp` and the source is an attack from the opponent's Pokémon:
- a working passive (or a tool, not `tools_off`) with `full_hp_only`: applies if `damage_before == 0`;
- `coin`: flip;
- on success: `damage = hp - 10`, then `discard_after`.

This is applied after all reductions and only to damage, not counters.

**Test:** Pikachu ex at full HP survives at 10 from 400 damage. At 10 damage taken, it is KO'd.

**Unblocks (21):** Annihilape me5-41 (12), Pikachu ex (6), Survival Brace (3).

---

### F24. [R3] Retaliation, on-damaged and on-KO triggers (M)

Generalize `on_damaged`. A record `(q, s, was_ko)` is queued in `atk.pend` by `deal_attack_damage` (all positions), and is resolved at the end of the attack (rules: after the attack's effects), before boomerang and `after_attack`.

**Trigger sources:**
1. Tool / special energy `on_damaged` (existing). New keys: `"active_only":true` (default for tools), `"holder":{…}` (Punk Helmet: Darkness).
2. Ability `{"trigger":"OnDamaged","active_only":true,"ko_only":false,"effects":[…]}` (Heatran: `StatusAttacker{Burned}`; Maractus: `ko_only:true`, `DamageAttacker{60}`).
3. Slot state from an attack: `{"op":"RetaliateNext","counters":6}` sets `Slot.retal_turn: u16, retal_n: u8` (Bouffalant 6, Mega Slowbro ex 12). Any position.

**Effects:**
- `DamageAttacker{amount}` (counters; existing).
- `StatusAttacker{status}`.
- `MoveAttackerEnergyToBench`: Handheld Fan. The chooser is the **defender's owner**: `Phase::Choose(o)`, first `Src::Attached` on the attacker, then a Slot choice on the attacker's Bench. It resumes the attack finish. If the attacker has no Bench, nothing happens.

Retaliation counters placed on the attacker are not "attacks", so they ignore attack shields. They respect F19 Ability-effect prevention when the source is an Ability.

**Test:**
- Handheld Fan: the defender's choice moves energy even when the holder was KO'd.
- Maractus triggers only on KO.
- Bouffalant's 60 lands on any attacker that damages it.

**Unblocks (52):** Handheld Fan (40), Punk Helmet (5), Maractus (4), Bouffalant (1), Heatran (1), Mega Slowbro ex (1).

---

### F20. [R3] Cost modifiers: attack and retreat (M)

**JSON:**

| Card | Encoding |
|---|---|
| Bloodmoon Ursaluna ex Seasoned Skill | `{"op":"CostLess","attack":"Blood Moon","per":"OppPrizesTaken","symbol":"Colorless"}` (passive) |
| Kyurem Plasma Bane | `{"op":"CostSet","attack":"Trifrost","cost":["Colorless"]}` + `Require OppDiscardHas{1,{name_has:"Colress"}}` |
| Conkeldurr Gutsy Swing | attack-level field `"free_if":{"c":"SelfHasStatus"}` |
| Nighttime Mine | stadium `{"op":"StadiumCost","delta":1,"filter":{"tera":true}}` |
| Sparkling Crystal | tool `{"op":"ToolCost","delta":-1,"symbol":"Any","holder":{"tera":true}}` |
| Counter Gain | tool `{"op":"ToolCost","delta":-1,"symbol":"Colorless","cond":{"c":"MorePrizesThanOpp"}}` |
| Hop's Choice Band | tool `{"op":"ToolCost","delta":-1,"symbol":"Colorless","holder":{"owner":"Hop"}}` |
| Rillaboom Drum Beating | `{"op":"DefenderCostUp","attack":1,"retreat":1}` → `Slot.cost_up_turn: u16, cost_up_atk: u8, cost_up_ret: u8` |
| N's Castle | stadium `{"op":"StadiumRetreat","set":0,"filter":{"owner":"N"}}` |
| Gravity Gemstone | tool `{"op":"ToolRetreatBoth","delta":1}` (while holder Active: both Actives +1) |

**Semantics:** `fn attack_cost(&self, pool, q, s, card, i) -> ([u8; N_TYPES], any_less: u8)`:
1. Start from the printed cost; apply `CostSet` / `free_if`.
2. Add `+Colorless` symbols (stadium, debuff).
3. Remove Colorless symbols for `-Colorless` modifiers (never below 0).
4. `any_less` counts "1 Energy less of any type".

`attack_missing()` = min over removing `any_less` symbols of any type of `missing()`. It tries each type present in the cost (≤10 tries).

Retreat: `retreat_cost_of` applies set-to-0, then +delta from both Actives' Gravity Gemstone and the debuff, then the existing tool reductions.

**Hooks:**
- `legal_main` attack loop and Retreat.
- `bots.rs`: every `slot_missing(sl, &atk.cost)` (lines 70 and 166, plus `best_bench` in the engine) becomes `g.attack_missing(pool, q, s, i)`.

**Tests:**
- Ursaluna after 4 opponent prizes taken costs 1 Colorless.
- Sparkling Crystal on a Tera with cost [W,W,C] is payable with [W,W].
- N's Castle: an N's Pokémon retreats for 0.

**Unblocks (167):**
- Bloodmoon Ursaluna ex (73)
- N's Castle (34)
- Kyurem (31)
- Nighttime Mine (15)
- Sparkling Crystal (4)
- Counter Gain (3)
- Conkeldurr (2)
- Rillaboom (2)
- Hop's Choice Band (2)
- Gravity Gemstone (1)

---

### F21. [R3] Conditional energy provision and +HP energy (M)

**JSON:**

| Card | Encoding |
|---|---|
| Meganium Wild Growth | `{"op":"PassiveEnergyBoost","filter":{"kind":"BasicEnergy","type":"Grass"},"provides_each":2}` (doesn't stack: the max applies) |
| Ignition Energy | `"provides":["Colorless"], "provides_if":{"holder":{"evolution":true},"provides":["Colorless","Colorless","Colorless"]}, "end_turn_discard":true` |
| Neo Upper Energy | `"provides":["Colorless"], "provides_if":{"holder":{"stage":2},"provides_any":2}` |
| Team Rocket's Energy | `"provides_flex":{"n":2,"types":["Psychic","Darkness"]}, "attach_only":{"owner":"Team Rocket"}` |
| Growing Grass Energy | `"provides":["Grass"], "hp_bonus":{"amount":20,"holder":{"type":"Grass"}}` |

**State:** `Slot.flex: [(u16 /*type mask*/, u8 /*units*/); 2]` (+6 bytes). `hp_bonus` is shared with F09.

**Semantics:**
- `recount(q, s)` reads the holder, its stage, and `Player.e_mods` (bit GRASS_X2, set by `refresh_energy_mods(q)`). It fills `ecount`, `eany`, `flex`, `etotal`.
- `missing()` gets a flex step:
  - after fixed types, cover each typed deficit with flex units whose mask contains the type;
  - try both pool orders when 2 pools exist;
  - then use `eany`;
  - the remaining units pay Colorless.
- `attach_only`: Attach actions and effects are illegal to other holders. If the holder stops matching (e.g. an F25 swap), discard the card. Check in `recount`.
- **Recount triggers** (`recount_all(q)`): the Pokémon set changes (put in play, KO, evolve, devolve, swap) **and** some card involved has `CardDef.affects_energy`; a stadium change; an ability-lock change. This avoids per-step work.

**Bots:** `energy_helps` must evaluate via `recount` on a scratch slot copy rather than reading `d.provides`.

**Tests:**
- Meganium in play: a Grass Pokémon with 2 Basic Grass pays [G,G,G,G].
- TR Energy pays [P,D].
- Ignition on a Stage 1 pays [C,C,C].
- Growing Grass on a Grass Pokémon gives +20 HP.

**Unblocks (131):** Meganium (44), Growing Grass Energy (41), Team Rocket's Energy (23), Ignition Energy (21, also F23), Neo Upper Energy (2).

---

### F23. [R3] End-of-turn and after-attack triggers (S)

**JSON:**
- Energy `"end_turn_discard": true` (Ignition: if attached to one of your Pokémon at the end of your turn).
- Tool `"end_turn": [effects]` (Powerglass: `[Require SelfActive, Optional{n:1}, Attach{from:Discard,n:1,filter:{kind:BasicEnergy},to:{where:Self}}]`).
- Energy `"boomerang": true`.

**Semantics:**
- `end_of_turn(p)` runs at the start of `checkup()` for the current player, before conditions are applied ("end of turn" precedes Checkup):
  - discard flagged energies on p's Pokémon (Ignition);
  - run tool `end_turn` lists through `run_effects(list=4)`. Pausable: `Resume.list=4`; finishing resumes `checkup_rest()`.
- Boomerang: while `atk.active`, `discard_energy` on the attacker's own card with `boomerang` (discarded by an effect of the attack) records the card in `atk.boomer`. Before `after_attack`, if the attacker is still in play, the cards are moved back from discard and re-attached.

**Gate:** `Pool.any_end_turn: bool`.

**Tests:**
- Ignition is discarded at end of turn even if no attack was made.
- Boomerang returns after a `DiscardSelfEnergy`, but not after retreat.

**Unblocks (53):** Boomerang Energy (27), Ignition Energy (21, also F21), Powerglass (5).

---

### F22. [R3] Extra attack: Festival Lead (M)

**JSON:** ability `{"trigger":"Passive","effects":[{"op":"Require","cond":{"c":"StadiumIs","filter":{"name":"Festival Grounds"}}},{"op":"AttackTwice"}]}`.

**State:** `Player.attacks_done: u8` (reset `begin_turn`) and `Game.attack_only: bool`.

**Semantics:**
1. After the first attack's `after_attack` has processed KOs and all promotions (opponent first), check whether:
   - the game isn't over;
   - the current player's Active has the same `uid` as `atk.uid`;
   - `attacks_done == 1`;
   - its working passive has `AttackTwice`.
2. If all hold, set `After::SecondAttack` → `phase = Main`, `attack_only = true`.
3. `legal_main` with `attack_only` lists only `Attack(i)` (normal cost / lock / confusion rules) and `EndTurn` (decline).
4. The second attack ends with the normal checkup.
5. Effects like "can't attack during your next turn" from attack 1 don't block attack 2.
6. If the first attack did not KO, attack 2 targets the same Defending Pokémon.

**Bots:** always take the second attack (heuristic 200).

**Test:** Dipplin + Festival Grounds: two `Attack` actions in one turn, and the second hits the newly promoted Active.

**Unblocks (125):** Dipplin sv8pt5-10 (62), Goldeen (32), Seaking (31). Thwackey's condition is in F03.

---------------------------------------------------------------------------------------------------

## 4. Structural [R4]

### F25. [R4] Attack copying (L)

**JSON:**
```json
{"op":"CopyAttack","from":"OwnBench","filter":{"owner":"N"}}                 // N's Zoroark ex Night Joker
{"op":"CopyAttack","from":"OppActive","filter":{"tera":true}}               // TR Mimikyu (copy only if opp Active is Tera)
{"op":"CopyAttack","from":"OppActive"}                                       // Zoroark Foul Play; Sudowoodo: [Flip, SkipUnless Heads n1, CopyAttack]
{"op":"CopyAttack","from":"MillTop","filter":{"kind":"Pokemon","rule_box":false}}  // Slowking Seek Inspiration
{"op":"PassiveUseBenchAttacks","filter":{}}                                  // Mew ex Memory Helix (costs paid by Mew)
```

**Semantics:**
- `CopyAttack` is a pass-0 op:
  1. Build candidates `(card, atk idx)` into `opts`, excluding attacks containing `CopyAttack` (depth 1).
  2. Use `PickOpt`, or auto when there is one candidate.
  3. Re-enter `attack_run` with `atk.card/atk.atk` = the copied attack and `idx=0`. Base damage = the copied damage; the attacker's type is used for W/R.
  4. The copied attack's `Require`s are evaluated for the attacker; if one fails, it does nothing.
  5. The cost of the copied attack is ignored, because the copying attack's cost was paid.
- `MillTop`: discard the top card. If it doesn't match the filter, the attack does nothing.
- Memory Helix:
  - `legal_main` adds `Action::Attack(0x10 | b<<2 | j)` for each Benched slot b and attack j where `attack_missing` (F20) of Mew against that attack's cost == 0 and its Requires hold.
  - `do_attack` decodes the code into (card, j).
  - Locks by attack name (F06) are stored against the Mew slot's index space; use name hashing for copied/bench attacks: `atk_lock` keyed by a 3-bit hash of the name.

**State:** uses `atk.card/atk.atk` (F17) and `opts`.

**Bots:** `attack_estimate` for a `CopyAttack` = max over candidates; Memory Helix actions are normal attacks.

**Tests:**
- Night Joker copying a Benched N's Pokémon's attack deals its damage with Zoroark's type.
- Slowking milling a Trainer does nothing.
- Mew lists a Benched attack only when Mew can pay its cost.

**Unblocks (126):** N's Zoroark ex (45, also F13), Slowking (31), Mew ex (24), TR Mimikyu (17), Ethan's Sudowoodo (8), Zoroark (1).

---

### F26. [R4] Evolution rules: same turn, alternate source, from deck, devolve (M)

**JSON:**
- Stadium `{"op":"EvolveAnytime","filter":{"type":"Grass"},"into":{"type":"Grass"}}` (Forest of Vitality; never during the player's first turn).
- Ability `[Require SelfActive, {"op":"PassiveEvolveEarly"}]` (Eevee Boosted Evolution: can evolve on the first turn and the turn played).
- Ability `{"op":"PassiveEvolvesInto","filter":{"ex":true,"evolves_from":"Eevee"}}` (Eevee ex Rainbow DNA).
- `{"op":"EvolveFromDeck","target":"Self|Choose","filter":{…},"chain":false,"ignore_turn":false}`.
- `{"op":"Devolve","filter":{"type":"Psychic"}}` (Strange Timepiece; target = own evolved matching).

**Semantics:** `fn can_evolve(q, s, card) -> bool` replaces the inline check in `legal_main`:
- name relation: `card.from == top.name_id`, OR the top has a working `PassiveEvolvesInto` matching the card;
- timing: `(turn >= 3 && entered < turn)`, OR stadium `EvolveAnytime` matches both (and not the player's first turn), OR `PassiveEvolveEarly` on that slot;
- not `evolve_lock_turn` (F06).

`EvolveFromDeck`:
- Choose target (Slot), or Self.
- Pick a deck card (Cards with dynamic filter `evolves onto sel[0]`) and call `evolve_slot` (no OnEvolve trigger: not played from hand).
- `chain:true` (Grand Tree): then optionally a Stage 2 onto the same slot, ignoring `entered`.
- `ignore_turn` (Salvatore: "on a Pokémon put down during setup or put into play this turn") lifts the timing rule but not the first-turn rule. Salvatore's filter `{has_ability:false}`.
- Dwebble Ascension: `target:Self`.

`Devolve`:
- Choose a slot with `depth ≥ 2` matching the filter.
- `PickOpt` k = how many evolution cards to remove (1..depth-1).
- Pop them to hand; `entered = turn`; `clear_attack_effects`; clear status if Active; `recount`.
- KO via `midturn` if damage ≥ the new HP.

**Tests:**
- Forest of Vitality: a Grass Basic played this turn evolves into a Grass Stage 1 (not on turn 1/2 for that player).
- Eevee ex accepts Sylveon ex from hand.
- Strange Timepiece returns a Stage 2 to hand and the Basic can't evolve again this turn.

**Unblocks (105):**
- Forest of Vitality (54)
- Dwebble (26, also F17)
- Strange Timepiece (10)
- Salvatore (6)
- Grand Tree (5, also F16)
- Eevee sv8pt5-74 (2)
- Eevee ex (2)

---

### F27. [R4] 8-slot Bench: Area Zero Underdepths (L)

**JSON:** stadium `{"op":"BenchSize","n":8,"cond":{"c":"HaveTera"}}`.

**State:**
- `pub const MAX_SLOTS: usize = 9`; `Player.slots: [Slot; MAX_SLOTS]`.
- This is about +3×75 B per player, roughly +450 B (+~28%) per `Game` copy. Measure games/s before and after. If the cost is unacceptable, make it a cargo feature `bench8` that is enabled only when the pool contains a `BenchSize` card.

**Semantics:**
- `fn bench_max(q) -> usize` = 8 if a `BenchSize` stadium is in play and its cond holds for q, else 5.
- Replace every hard-coded 6 (`state.rs:146,184`; `engine.rs:405,558,606,701,1315,1641,1682`; `bots.rs:296,361`) with `1 + bench_max(q)` or `MAX_SLOTS`.
- **Shrink rule:** `check_bench_overflow()` runs at the end of `step`, after `process_kos`, and after a stadium is replaced/discarded.
  - For each player with `n-1 > bench_max(q)`: `Phase::Choose(q)` Slot over the Bench "discard this Pokémon" until it fits.
  - If the stadium itself left, the player who played it goes first (`stadium_owner` before removal).
  - Discarded Pokémon go to discard with all attached cards; no prizes.
- PerBench scalers, Morty's etc. automatically count up to 8.

**Tests:**
- With Area Zero and a Tera in play, 8 Benched are allowed.
- KO the only Tera → the player must discard down to 5 (choice).
- Replacing the stadium makes both players shrink, owner first.

**Unblocks (121):** Area Zero Underdepths (121).

---------------------------------------------------------------------------------------------------

## 4b. Engine-integrity features

### F28. [R1] No engine-made choices: convert every heuristic choice in engine.rs (L)

**Requirement:** after this feature, `src/engine.rs` contains no decision heuristics.
- The engine only enumerates legal options and applies the one picked.
- `best_target`, `distribute`, `accel_target`, `best_bench`, `pay_discard`, `auto_search`, and the "first match" `position(..)` picks move to `bots.rs` as `hint_*` functions.
- **CI guard:** a unit test that does `include_str!("engine.rs")` and asserts none of those identifiers appear there.

**Mechanism:** everything below uses F10's `ChoiceKind` and the F17 attack pause. There is nothing card-specific.
- Engine-internal decisions that are not tied to an effect list (retreat payment, Trainer discard cost, mulligan draws) set `choice.purpose` to one of: `RetreatPay`, `TrainerCost`, `MulliganDraw`, `TriggerYesNo`.
- `finish_choice` dispatches on `purpose`, e.g. it completes the retreat swap after payment.
- The resume stack (F10, depth 2) covers nesting, e.g. a Trainer discard cost, then the Trainer's own Search.

**Audit of `src/engine.rs`.** Every engine-made choice found, with the replacement. "Chooser" is who decides; "Auto when" lists cases where all options are provably equivalent, so no phase is opened.

| # | Where (engine.rs) | Today | Becomes | Chooser | Auto when |
|---|---|---|---|---|---|
| 1 | `Game::new` mulligan bonus (l.134-137) | draws `min(mull,6)` automatically | `PickAmount 0..=mull` before `Phase::Setup` (purpose `MulliganDraw`); rules: "may draw up to that many" | the non-mulliganing player | `mull == 0` |
| 2 | `step(Retreat)` (l.833-847) | discards the *last* attached energies | `PickEnergy` on the Active, repeated until paid units >= cost (purpose `RetreatPay`), then swap | retreating player | all attached cards are the same id, or the cost = every card |
| 3 | `play_trainer` -> `pay_discard` (l.1008, 1014) | lowest-value cards | `PickCard{Hand}` x `discard_cost`, `min = n`, *before* the effects run (purpose `TrainerCost`) | player | the hand minus the card has exactly n cards |
| 4 | `run_effects` ability gust (l.968-969) | `best_target` on the opponent's Bench | `PickSlot` on the opponent's Bench | player | 1 Benched |
| 5 | `run_effects` ability `OppEnergyDiscard` (l.970-971) | always the opponent's Active | `PickSlot` (per the card's `where`) | player | - |
| 6 | `OppEnergyDiscard` card picked (l.1244) | last attached (or last special) | `PickEnergy` on the target | player | one distinct id |
| 7 | `RecoverEnergy` (l.1183) | first Basic Energy in discard | becomes `Search{from:Discard, filter:BasicEnergy}` (pick each) | player | one distinct id |
| 8 | `RecoverPokemon` (l.1195) | highest stage | `Search{from:Discard, filter:Pokemon}` | player | - |
| 9 | `GustAndSwitch` own switch (l.1217) | `best_bench` | `PickSlot` on own Bench (Prime Catcher) | player | 1 Benched |
| 10 | `MoveBasicEnergy` (l.1250) | the source with most energy, last basic | `PickSlot` source, then `PickEnergy` (F14 `MoveEnergy` sugar) | player | one source / one id |
| 11 | `RareCandy` Stage 2 (l.1264) | first matching in hand | `PickCard{Hand}` filtered to Stage 2 with root = target | player | one distinct id |
| 12 | `PlaceCounters` (l.1282) | `best_target` | `PickSlot` per `where` | player | one legal slot |
| 13 | `DistributeCounters` (l.1286, 283) | KO-maximizing `distribute` | repeat {`PickSlot`, `PickAmount 1..=left`} until left = 0 ("in any way you like"). That is 2 decisions per target, not one per counter. | player | one legal slot |
| 14 | `MoveCounters` (l.1287) | from my most damaged to `best_target`, max amount | `PickSlot` source (own damaged), `PickSlot` dest, `PickAmount 0..=min(n,counters)` ("up to") | player | - |
| 15 | `BenchFromDiscard` (l.1313) | first matching Basic | `Search{from:Discard, dest:Bench, filter}` | player | one distinct id |
| 16 | `AttachFromHand` (l.1327) | first matching energy | `PickCard{Hand}` (the energy type matters) | player | one distinct id |
| 17 | `DiscardFromHand` (l.1348) | first matching | `PickCard{Hand}`, `min = n` | player | one distinct id, or exactly n candidates |
| 18 | `accel` / `accel_target` (l.1081, 1050): `AccelFromDeck`, `AccelFromDiscard` | first matching energy card (type!) + heuristic recipient | F12 `Attach`: `PickCard` then `PickSlot` (recipient filter honored) | player | one id and one legal recipient |
| 19 | `AccelFromTop` recipients (l.1407) | `accel_target` per found energy | `PickSlot` per found card. "Rest to bottom": `PickCard` order into `Dst::Bottom` only where the text says "in any order"; where it says "shuffle", RNG | player | one legal recipient |
| 20 | `OppDiscardTo` (l.1170) | random | `Phase::Choose(o)`: `PickCard{Hand}` until n remain | **opponent** | hand <= n |
| 21 | `auto_search` inside attacks (l.1441, 1721) | heuristic | normal `Search` choice (F17 pause) | player | nothing to pick |
| 22 | attack `Snipe` (l.1730) | `best_target` | `PickSlot` on the opponent's Bench (not bench-protected) | attacker | one legal slot |
| 23 | attack `DamageAny` (l.1741-1765) | heuristic Active-vs-Bench | `PickSlot` on any opponent Pokémon (protected Bench excluded) | attacker | one legal slot |
| 24 | attack `SwitchSelf` (l.1775) | `best_bench` | `PickSlot` on own Bench | attacker | 1 Benched |
| 25 | attack `SelfEnergyToHand` (l.1781) | last attached | `PickEnergy` x n on the attacker | attacker | one distinct id, or n = all |
| 26 | attack `DiscardSelfEnergy` (l.1795) | last attached | `PickEnergy` x n (`min = n`) | attacker | same |
| 27 | attack `DiscardOppEnergy` (l.1804) | last attached on the opponent's Active | `PickEnergy` x n on the opponent's Active | attacker | same |
| 28 | `trigger()` OnBench / OnEvolve (l.896) | always runs | `YesNo` first when the ability is optional (`"optional": true`, the default for OnBench/OnEvolve, since the printed text says "you may") (purpose `TriggerYesNo`) | player | - |
| 29 | `Attach` `on_attach` effects (l.822) | always run (e.g. Jet Energy's "you may switch") | `YesNo` when `"optional": true` on the energy | player | - |
| 30 | attack "you may" parts | encoded as always-on | `Optional{n}` -> `YesNo` (F17) | attacker | the option is infeasible: auto-No |
| 31 | `GustAndSwitch` / `Gust` / `CoinGust` Trainer targets | already a real target parameter | unchanged | - | - |
| 32 | `OppSwitchOut`, KO promotion | already `Phase::Promote` | unchanged | - | - |

**Not decisions (stay RNG or forced):**
- Coin flips; shuffles; which face-down Prize is taken (no information, so equivalent to random).
- `OppHandBottomDraw` ("shuffle").
- `TargetEnergyToHand` / `DiscardEnergy all`, `HealAll`, `SpreadBench`, `CountersEach`: no choice.

**Determinize consistency:**
- A decision of the opponent during my turn (row 20, F24 Handheld Fan) is just `Phase::Choose(o)`, so `actor()` and `determinize(o)` are correct automatically.
- For row 1, determinize happens after setup only.
- The `TrainerCost` choice happens while the played Trainer is already out of the hand. Add `Game.in_flight: u16` (the card being played) and count it in `card_count`; it goes to discard after its effects.

**Action-space impact:**
- No combinatorial actions are introduced.
- The largest per-decision branching:
  - `PickCard` over distinct ids in a 60-card zone (<= ~30);
  - `PickSlot` <= 18;
  - `PickAmount` <= 13 (counters) or <= 7 (mulligan);
  - `YesNo` 2.
- Typical turns gain about 0-3 extra decisions. The rollout cost increase is measurable but small, because single-option phases are skipped via the "auto when" column.

**Bots:**
- The `hint_*` functions reproduce today's behaviour exactly, so `HeuristicAgent` is unchanged move-for-move (regression test: 1,000 seeded heuristic-vs-heuristic games give identical winners before and after F28).
- Greedy/MCTS now search these choices.

**Tests:**
1. The CI identifier guard.
2. Retreat with a [Grass, Double Turbo] Active pays with the chosen card.
3. Ultra Ball offers the discard choice before the search.
4. Xerosic's opponent keeps its own chosen 3.
5. Snipe can target a non-optimal Bench.
6. The heuristic regression test above.

**Unblocks directly (237):**
- Wellspring Mask Ogerpon ex (92, with F14/F17)
- Xerosic's Machinations (52)
- N's Zoroark ex Trade (45, with F25 for Night Joker)
- Prime Catcher (40)
- Morty's Conviction (7)
- Iris's Fighting Spirit (1)

Every currently "exact" card that uses rows 1-30 also becomes exact in decision terms. This is not counted in approx_all.json, e.g. Ultra Ball, Night Stretcher, recovery Items, all `Accel*` attackers, and all Snipe/DamageAny attackers.

---

### F29. [R2] Opponent-decklist prediction for determinize (L)

**Problem:** `Game::determinize(obs)` (engine.rs l.2003) re-deals the opponent's hand, deck and prizes from the opponent's **true** remaining cards. A searching agent therefore knows the exact composition of the opponent's 60, which is an information leak.

**Data:** the tournament lists in `decks/real/<tournament>/<place>_<Archetype>.txt`. This checkout has 718 `.txt` lists in 26 tournament folders; the coordinator counts 873, presumably after `build_pool.py` regenerates from the 894 `decks/limitless` JSONs. Load every list that `deck::load` accepts.
- Archetype label = the filename after `NN_` (e.g. `Dragapult_Dusknoir`).
- Optional placement weight: w = 1 / (1 + 0.1*(place-1)).

**New public-information state** (in `Game`, fixed-size, maintained only when `Game.track_info` is true, so self-play that uses oracle determinize pays nothing):
- `Player.seen: [(u16, u8); 32]` + `n_seen: u8`: for each card id, the maximum number of copies **ever simultaneously public**.
  - Updated by `note_public(q, c)` when a card enters discard, play (a Pokémon, an attached card or a tool), the stadium, or a revealed hand slot.
  - "Ever" matters: a card seen and later shuffled back still proves the list contains it.
  - About 97 B per player.
- `Player.known_hand: Zone<16>`: the opponent-visible cards in hand.
  - Added by revealing searches (`Search` with `"reveal": true`, the default when the printed text says "reveal"), by Eri / Claw of Darkness / Purrloin (the whole hand is revealed), and by cards returned from play to hand (Scoop Up Cyclone, `SelfToHand`).
  - Removed when that card leaves the hand.
  - Cleared on any hand shuffle or hand-to-deck.
  - 17 B per player.

**Model (lives in a new `src/oppmodel.rs`, not in `Game`):**
```rust
pub struct DeckModel { lists: Vec<(u16 /*archetype*/, f32 /*prior w*/, Vec<(u16, u8)> /*sparse counts*/)>,
                       marg: Vec<Vec<[f32; 5]>> /* per archetype, per card: P(count = 0..4) */ }
impl DeckModel {
    pub fn load(pool: &Pool, dir: &str, exclude: Option<&[u16]>) -> DeckModel;   // exclude = leave-one-out
    pub fn posterior(&self, g: &Game, opp: usize) -> Posterior;                    // once per agent decision
}
pub struct Posterior { w: Vec<f32> /* per list */, cdf: Vec<f32> }
impl Game { pub fn determinize_with(&self, pool: &Pool, obs: usize, seed: u64, post: &Posterior, model: &DeckModel) -> Game; }
```

**Posterior:**
- K = elementwise max(`seen`, current public multiset + `known_hand`).
- For each list L: `w(L) = prior(L) * prod_{c in K} f(L[c], K[c])`, where f = 1 if L[c] >= K[c], else eps^(K[c]-L[c]) with eps = 0.05.
- Optional negative evidence: after turn 6, a mild factor of 0.97 per turn for 4-ofs never seen. Off by default.
- The cost is about 718 lists x |K| <= 40 per decision; cache the `Posterior` per decision.

**Sampling one world** (`determinize_with`):
1. Sample L in proportion to w. If `max w < 1e-6` (an off-meta deck), build L by **repair** instead:
   - start from K;
   - take the archetype a* of the best-scoring list;
   - fill to 60 by sampling copies from `marg[a*]` (4-copy rule, <= 1 ACE SPEC, Basic Energy unlimited, >= 1 Basic Pokémon), reusing `deck::repair` logic.
2. Hidden multiset H = L - public_now - known_hand.
   - Since L contains K and K contains the public cards, |H| = 60 - |public| - |known_hand| = |hand - known_hand| + |deck| + |prizes|.
   - Assert in debug.
3. Deal: keep `known_hand` in the hand, then shuffle H into the remaining hand slots, the deck and the prizes.
4. The obs side is unchanged (obs knows its own list; `known_top` / `known_bottom` from F11 are honored); the RNG is reseeded as today.

**Agent wiring:**
- `GreedyAgent` / `MctsAgent` gain `model: Option<Arc<DeckModel>>`.
- When `Some`, they call `posterior` once per `act()` and `determinize_with` per world/iteration.
- The CLI gets `--opp-model decks/real` and `--oracle-determinize` (today's behaviour, kept for ablations).
- **Leak-free evaluation:** when the opponent's deck file itself is in `decks/real`, load with `exclude` = that list (leave-one-out), or hold out a whole tournament folder.

**Tests:**
1. `card_count` of both players is 60 after `determinize_with`.
2. All public zones (in play, discard, stadium, `known_hand`) are bit-identical to the real game.
3. With the public cards of a known Dragapult list at turn 4, the posterior mass on archetypes `Dragapult*` is >= 0.8.
4. An off-meta deck still gives a valid 60 via repair.
5. Measure the leak: MCTS(oracle) vs MCTS(model) win-rate delta over 2,000 seeded games, and report it.

**Unblocks:** no approx card; this is a bot-honesty feature. It also partly addresses §6.1, because `known_hand` keeps revealed hand cards fixed across determinizations.

---------------------------------------------------------------------------------------------------

## 5. State size budget (all features)

| Where | Added fields | Bytes |
|---|---|---|
| Slot (×9 per player with F27) | `uid u8, up_turn, healed_turn, atk_hit_turn, no_weak_turn, atk_lock u8 + atk_lock_turn, shield_turn + flags u8 + EffRef(4), cost_up_turn + 2×u8, retal_turn + u8, flex [(u16,u8);2], hp_bonus i16` | ~36 |
| Player | `groups_used [u16;4]+u8, unlimited_uses, supporter_card, last_atk_{uid,card,idx,turn}, prize_bonus+EffRef, legacy_used, ko_by_atk, ko_last_by_atk, evolve_lock_turn, stadium_lock_turn, team_red_{turn,amt,EffRef}, stadium_used, attacks_done, known_top, known_bottom, e_mods` | ~50 |
| Game | `Choice` (shrinks by ~100 B), `sel/x/ptypes/hold/opts`, `resume[2]`, `AttackCtx` (~24), `end_turn_pending`, `attack_only`, `atk_extra_prize`, `in_flight` (F28), `track_info` (F29) | ~+45 net |
| Player (F29) | `seen [(u16,u8);32]+u8`, `known_hand Zone<16>` | ~115 |

Without F27, Game grows by about 1.0 KB (≈1.6 → 2.6 KB). With F27 it is about 3.2 KB. If the F29 fields' copy cost matters, they can move to a side struct kept by the agent and updated from a step log. Everything stays fixed-size `Copy`; there is no heap.

Per-step overhead: all new checks are behind `Pool.any_*` flags computed at load. These cover ability locks, end-turn effects, shields, cost mods, energy mods, and Bench size. Pools without those cards pay ~0.

## 6. Cards that still cannot be exact (and why)

There are none at the **rules** level: every one of the 211 cards has an exact encoding once F01–F28 land. The residual
caveats are all outside the card text:

1. **Revealed-information memory for bots.**
   - Eri, Mega Absol ex Claw of Darkness and N's Purrloin show the opponent's hand. `determinize` re-deals that hand on the next decision, so the bot "forgets" what it saw.
   - This is rules-exact, but the bot plays with less information than a human would.
   - F29's `known_hand` fixes this for revealed hand cards: they stay fixed in every determinization.
   - What remains is cards the bot saw in the opponent's hand that later left it secretly, which is negligible.
   - `known_top` / `known_bottom` (F11) covers the deck-order cases: Ciphermaniac, Academy at Night, Drakloak bottom.
2. **Action-space blow-up, which is exact but costly.**
   - Alakazam Strange Hacking (move counters one at a time) and Arboliva Oil Salvo (6 picks) are exact.
   - MCTS branches widely there; the heuristic hint keeps rollouts sane.
3. **Pool coverage, not the engine.**
   - Slowking Seek Inspiration, Night Joker, Foul Play, Gemstone Mimicry, Try to Imitate and Memory Helix copy *other* cards' attacks.
   - If the copied attack is itself still `todo` / approx in the pool, the copy inherits that inexactness.
4. **Capacity limits.**
   - `MAX_ENERGY = 16` cards per Pokémon (Mega Venusaur / Iron Leaves stacking more is practically impossible).
   - `ko_cards: [u16; 4]` per turn (≥5 KOs in one turn: Sinistcha / Cofagrigus spreads could in theory exceed it; raise to 9 with F27).
   - `bonuses: [Bonus; 4]`.
   - These are not rules gaps, but should be `debug_assert`ed.
5. **Galvantula ex "or Pokémon V"** is exact only because no Pokémon V is legal in the current format.

---------------------------------------------------------------------------------------------------

## Implementation notes (Round 1)

Implemented: F01, F02, F10, F17, F28, F03, F04. Tests: `tests/features.rs`. Language: `EFFECTS.md` ("Round 1 additions").

**Decision core (F10) as built**
- `state::Choice` = `kind` (PickCard / PickSlot / PickEnergy / YesNo / PickAmount / PickOpt), `purpose`
  (`Effect`, `RetreatPay`, `TrainerCost`, `MulliganDraw`, `RunYesNo`, `AttachRecipient`), `zone`, `dest`, `eff: EffRef`,
  `step` (multi-step effects: MoveBasicEnergy, DistributeCounters, MoveCounters, GustAndSwitch…), `who` (owner of the
  zone / Pokémon read), `look/left/min/picked/sides/lo/n_opts/pending/ctx_slot/aux`. 22 bytes; no inline CardFilter.
- `TriggerYesNo` became the general `RunYesNo`: "run the effect list on top of the resume stack, or drop it". It
  serves optional OnBench/OnEvolve abilities and optional `on_attach` energy.
- `Zone8` is the extended `Src` (`Hand`, `OppHand` added; `OppHand` is normalised to `who = opponent, zone = Hand`).
  `Prizes` was not added (no user).
- `Dst::OppBottom` was dropped: destinations belong to the owner of the zone searched, so `from: OppHand,
  dest: Bottom` already means the opponent's deck. Internal `AttachSelf` (AttachFromHand) and `Evolve` (Rare Candy)
  were added.
- Registers: `sel`, `x`, `hold` (8 cards; also holds AccelFromTop's found energy) are in. `ptypes` (F11) and the
  `opts` payload array (no Round-1 user) are left for Round 2. Resume stack depth 2 (Round 1 never nests beyond 1).
- Auto-resolution is generic: after every `step`, `settle()` applies any decision with exactly one legal answer,
  instead of per-op "auto when" checks. Extra no-decision shortcuts where only the order would differ: retreat
  when every attached card is needed, a discard cost equal to the whole hand, "discard/return n energy" when n ≥
  attached.
- Card ids identify picks; for attached cards the engine removes the last attached copy, for zones the first.
- `determinize` keeps obs's deck order only while obs is searching its own deck (design: during any
  `Choose(obs)`), and keeps the opponent's hand while obs picks from it. Cards out of their zone mid-resolution
  (`in_flight`, `pending`, `hold`) are counted by `card_count` and never re-dealt.

**F17**: `AttackCtx` has only the Round-1 fields (`active card atk pass idx flags dmg on`); `target/uid/boomer/pend`
come with F18/F22–F24. `Optional` is always resolved in pass 0, so it may guard pass-1 effects. `SkipUnless/SkipIf`
are evaluated lazily in pass 0; one whose condition reads registers (`XGe`, `SelHasActive`) and that guards a
pass-1 effect is evaluated in pass 1. `DamageAny` now honours the attack's IgnoreWR / NoWeakness / IgnoreEffects flags.

**F28**: all 32 rows. `OppDiscardTo` opens `Choose(opponent)`; `RecoverEnergy/RecoverPokemon/BenchFromDiscard/
AttachFromHand/DiscardFromHand/Accel*/RareCandy` are card picks with their own filters (no JSON change needed);
`AccelFromTop` (Metang: "attach any number … in any way you like") gets a recipient pick per found card and
`StopPick` (the rest go to the bottom with the other cards). `MoveCounters` amount is 0..=min(n, counters).
The hints live in `bots.rs` (`hint_choice`, `hint_best_target`, `hint_distribute`, `hint_accel_target`,
`hint_best_bench`, `hint_pay_discard`, `hint_search_score`); `heuristic_pick` follows them without consuming its RNG.
Heuristic regression (`tests/heuristic_fixture.txt`, recorded with the pre-F28 engine): 999/1000 games identical;
the remaining one differs because equal-id cards taken from the discard pile leave it in a different order, which
flips a later tie-break. The test requires ≥ 99.5 %.
- Row 29: no current `on_attach` energy is "you may" (Jet Energy's text is mandatory); the field exists (`optional`).

**F03**: `first_turn: "if_first"` is accepted but equals `true` in this engine (turn 1 is always the first
player's turn; going second, Supporters are legal on turn 2 anyway) — Proton and Carmine were already exact.
`swap_active` sets `up_turn` and clears status; clearing attack effects on the old Active is F06 (Round 2).
`KnockOut` ignores effect immunity until F19.

**Not in Round 1** (still approx, need later features): Gwynn, Naveen, Hand Trimmer (F13), Metagross Metallic
Hammer (Metal-only discard, F14), Team Rocket's Giovanni (F15), Mega Absol ex (F13).

---------------------------------------------------------------------------------------------------

## Implementation notes (Round 2)

Implemented: F05, F06, F07, F11, F12, F13, F14, F15, F16, F29. Tests: `tests/features.rs` (second half, synthetic
pool `SYN2` plus real-card tests). Language: `EFFECTS.md` ("FEATURES.md Round 2 additions").
Coverage (`python -I tools/build_pool.py`): tournament cards exact 242 → 328, approx 165 → 79; weighted by decks
exact 81 % → 93 %; fully exact tournament decks 0 → 228. Every remaining approx card needs a Round 3/4 feature
(or a Tool/Energy holder filter on `ToolHp`/`on_damaged`, e.g. Cynthia's Power Weight, Punk Helmet).

**General mechanisms added**
- `FRef` (cards.rs): a `CardFilter` stored out of line in `Pool.filters` (collected in a thread-local while
  `Pool::from_json` parses). New filter-valued fields (`Search.alt`, `AttachTo.filter`) use it, so `Effect` stays
  492 bytes and `Copy` (inline filters would have pushed it past 700 B).
- List ids: `MODE_LIST = 240 + m` (Trainer modes) and `STADIUM_LIST = 250` (stadium action); attacks are
  `ATK_LIST..MODE_LIST` (`is_attack_list`). **Design fix:** §F16's "`Resume.list = 5`" collides with attack 2 (3 + 2).
- `AttackDef.pass0` (bit mask, computed at load) replaces `is_pass0(e)`: scalers/flags plus every X-producing effect
  that a later `PerX` reads (F14's classifier). Non-scaler pass-0 effects run through `attack_pass1` and may pause.
- `PickSlot` `StopPick` rule is now `picked >= min` (was `min == 0`); every Round-1 slot choice is unchanged.
- `Choice` gained `picked_alt` (Search alt pool) and `cardx` (MoveEnergy: the card still attached while its
  recipient is picked). `Game` gained `ptypes`/`ctypes` (types picked this resolution / this choice),
  `atk_extra_prize`, `end_turn_pending`, `track_info`. Game is now ≈ 2.5 KB.

**F05**: `status_immune(q, bit)` (stadium `NoStatus`, energy `status_immune`, passive `PassiveStatusImmune`);
`inflict` ignores immune conditions; "recovers" is `cure_if_immune`, called from `recount` (attach / remove energy,
evolve), stadium play and the start of `checkup` (`swap_active` already clears status). A curing Trainer
(`CureStatus`/`CureOne` in its effects → `CardDef.cures`) may target an undamaged Active with a condition.
`CureOne` is a `PickOpt` over the present conditions (hint: Paralyzed > Asleep > Confused > Burned > Poisoned).

**F06**: `ability_off(q, s)` replaces `abilities_off(d)` everywhere (passives, `legal_main`, triggers, checkup);
`PassiveAbilityLock.side` also accepts `Own`. Play locks apply to every hand card (Legacy Energy is an ACE SPEC:
attaching it is "playing" it). Reading: Evolution Jammer's evolve lock also blocks Rare Candy (it puts a Stage 2
from hand onto a Pokémon). `PassiveNoCounterMove` makes `MoveCounters` do nothing (F18's `MoveCountersChoose`
must check `counters_locked` too). `Slot::clear_attack_effects` runs in `swap_active` (old Active) and `evolve_slot`;
`Slot::lock_attack` merges locks for the same turn (own +2, defender +1 can coincide). Heuristic regression still
≥ 99.5 % identical.

**F07**: as designed. The attacker filter of `TurnPrizeBonus` is read through `Player.prize_bonus_ref` and matched
against `atk.card`; `process_kos(by_attack)`; `atk_hit_turn` is set by the main hit, `Snipe`, `DamageAny`,
`SpreadBench` (counters never set it). `KoLastTurn{by_attack}` / `KoLastTurnMatch{by_attack}` read `ko_last_by_atk`.

**F11**: as designed, plus: `Src::Top` picks shrink the look window (`look -= 1`; before, a second pick from a
`look: 7` search could see an 8th card — fixed), `Src::Bottom` picks keep the deck order. `distinct_types` reads
`ctypes` (this search), `distinct_from_prev` reads `ptypes` (this resolution). `dest: "Attach"` is an alias of
`AttachChosen` with the Search's `to`. `reveal` defaults to "the search has a filter" (cards from the discard are
always public). `known_top` / `known_bottom` are kept by draw, shuffle, mill, `Dst::Top/Bottom`, `rest: Bottom`,
and cleared conservatively wherever unknown cards go under the deck. Deviations: `HandToBottom` / `CoinDraw` take
`both: bool` instead of `who`; `OppHandPick` is just `Search{from: OppHand}` (with `dest: Discard | Bottom`).

**F12**: as designed; `to.where: Self` uses the internal `Dst::AttachSelf` (no choice); `one_target` opens the
recipient pick only if a matching card exists (a failed deck search still shuffles). `CoinCount{flips}` (X = heads)
added for Kaleidowaltz. The old `Accel*`/`AttachFromHand` ops are unchanged. Hint: `hint_accel_target`, now
restricted to legal recipients.

**F13**: `DiscardFromHand{min, upto, min_to_draw}`; `DiscardTo`, `OppDiscardFromHand`, `DrawX`, `DrawUntilInPlay`.
Deviation: no `BothDiscardTo` — Hand Trimmer is `[OppDiscardTo 5, DiscardTo 5]` (composable). Hints: X-count
discards before a `PerX` stop as soon as the attack KOs (`hint_x_stop`); other "up to" discards stop at the minimum
unless a `DrawX` follows; picks from the opponent's revealed hand take their most valuable card.

**F14**: one state machine for `DiscardEnergy` / `MoveEnergy` (`de_unit`): step 1 `PickSlot` holder (skipped when
there is one holder), step 2 `PickEnergy` card, step 3 `PickSlot` recipient (Move). "Take every matching card" is
automatic when `all` or when the minimum already equals everything that matches. X counts cards. Super Potion is
`[Heal 60, DiscardEnergy{who: Self}]`: its target is always damaged, so "if you healed any" always holds. The legacy
`MoveBasicEnergy` / `DiscardSelfEnergy` ops were kept (not re-mapped). `SwitchSelfIn` is handled in `run_effects`
so later effects of the list follow the moved Pokémon.

**F15**: as designed; new trainer targets `OppToolOrSpecial`, `OwnPokemon` (needs another Pokémon in play),
`OwnBasic`; `Dst::Swap` (the replaced card goes to the zone the pick came from) serves both Transformation Tome and
Ditto. `GustChoose` exists for Giovanni (Prime Catcher keeps `GustAndSwitch`, exact since R1).

**F16**: `CardDef.action`, `Player.stadium_used`, `Action::StadiumAct`; `EndTurn` sets `end_turn_pending`, honoured at the
end of `step` once the phase is back to Main. Lumiose City is `[Require BenchSpace, Search → Bench, EndTurn]`
(new cond `BenchSpace`). Grand Tree waits for F26.

**F29** (`src/oppmodel.rs`): `DeckModel::load(pool, "decks/real", exclude)` reads every list `deck::load` accepts
(721–724 lists, 50 archetypes; archetype = file name after `NN_`, prior 1/(1+0.1·(place−1))), dense per-list counts.
`posterior` uses log weights (prior · eps^missing, eps = 0.05) over the evidence K = max(`seen`, public now + known
hand). `determinize_with` samples a list, patches it to T = max(L, K) and trims T back to 60 by dropping random
copies K doesn't need (instead of the marginal-based repair: an off-meta deck gets the best-matching list plus all
observed cards), deals T − public − known hand into the hidden hand slots, deck and Prizes, and falls back to
`determinize` if that can't be dealt. State: `Player.seen_c/seen_n [48]` (+ `n_seen`) and `known_hand: Zone<16>`,
updated only when `Game.track_info` (`update_info` at the end of every `step`: seen = max with the public multiset,
known_hand ∩ hand; reveals by filtered searches, discard→hand, cards returned from play, the whole hand on `OppHand`
picks; cleared when the hand is shuffled away). Rollout worlds have `track_info = false`.
Agents: `bots::Worlds` (model + cached posterior per decision), `AgentKind::make_with(seed, model)`,
`Agent::wants_info` (then `play_game` turns tracking on). CLI: `play/arena --opp-model decks/real`
(`--opp-model-for a|b|both`, `--compare pilots|decks`); the two decks played are always left out of the model.
Leak measurement (oracle determinize = A vs model = B, decks swapped):
greedy:2, Dragapult vs Alakazam/Dudunsparce 50.5 % ± 2.2 (2,000 games); mcts:100 same pair 50.8 % ± 3.1 (1,000);
greedy:2, Crustle vs N's Zoroark 49.9 % ± 2.2 (2,000); mcts:100 same pair 47.8 % ± 3.1 (1,000) — no measurable
cost of removing the leak (A, the oracle, is never significantly ahead).

**Performance** (`ptcg bench --games 40000`, random, 1 core): before ≈ 14.7k games/s on this machine (17k in the
brief), after ≈ 17–18k games/s; all new checks are behind `Pool.any_*` flags.

**Left for Round 3**: F18, F19, F09, F08, F24, F20, F21, F23, F22 (and F25–F27 in Round 4). Notable cards still approx:
Oil Salvo / Twin Shotels / Trifrost / Mirage Barrage / Strange Hacking (F18), Dig / Hide 'n' Sneak / Repelling Veil /
Mist & Rocky Fighting Energy / Spherical Shield (F19), Blood Moon and other cost changes (F20), Wild Growth / Team
Rocket's Energy / Growing Grass (F21), Festival Lead (F22), Heatran's Incandescent Body and Handheld Fan (F24).

---------------------------------------------------------------------------------------------------

## Implementation notes (Round 3)

Implemented: F18, F19, F09, F08, F24, F20, F21, F23, F22, plus the Round-2 leftover (a holder filter for Tool /
Special Energy effects). Tests: `tests/features.rs` (end of the file, synthetic pool `SYN3`, a Round-3 fuzz, a
heuristic/greedy smoke test and real-card tests). Language: `EFFECTS.md` ("FEATURES.md Round 3 additions").
Coverage (`python -I tools/build_pool.py`): tournament cards exact 328 → 393, approx 79 → 14; weighted by decks exact
93 % → 98 %; fully exact tournament decks 228 → 418. The 14 remaining approx cards all need Round 4 (attack copying,
evolution rules, devolving, 8-slot Bench).

**§3.0 as built.** `Game::attack_damage(pool, p, base, q, s, flags) -> (dmg, berry)` (pure, also used by bots) and
`deal_attack_damage` (coin prevention, survive clamp, `atk_hit_turn`, on-damaged queue, ToolReduce `discard_after`).
`hit(q, s, base, extra_flags)` wraps both; the main hit, `Snipe`, `DamageAny`, `SpreadBench`, `DamageMulti` and
`ToTarget` all use it (the duplicated W/R code of `DamageAny` is gone). Consequences: reductions on a Benched target
(e.g. `PassiveReduceAll`) now apply to Snipe / spread damage; `WeakenDefender` and `damage_minus` apply to every
target of the opponent (the texts say "attacks do N less damage"); the Tera Bench rule is checked inside the pipeline
(also for own-Bench spread). `AttackCtx` gained `target, uid, attacker, boomer[2], pend[6], pidx, psrc` (40 B).

**F18**: `ToTarget` is classified pass 0 at load (bit in `AttackDef.pass0`) and opens its pick there; `NO_TARGET` when
nothing can be picked (e.g. Bench-only with an empty Bench). `DamageMulti` picks accumulate in `Game.mhits[6]`
(repeats add up) and the hits are dealt when the last pick is made; the minimum is `targets` (distinct: capped at the
number of legal Pokémon). `MoveCountersChoose{all:false}` moves 1 counter per (source, destination) pair until
`StopPick` (capped at 30 moves); it checks `PassiveNoCounterMove`. `Heal{target:"Choose"}` is a PickSlot. New cond
`AnyUsedAttackLastTurn` (deviation: §F18 implied a field on `UsedAttackLastTurn`; a separate cond keeps old code valid).

**F19**: `Slot.shield_turn/shield_flags/shield_ref` replace `protect_turn` (`sh::DMG | sh::FX`, `sh::KEEP` for a
Trainer-granted shield, which `clear_attack_effects` keeps). **Design fix:** `Protect`/`CoinProtect` used to set the
attack's FAIL flag (the whole attack, including effects not done to the shielded Pokémon, did nothing); every current
user prints "prevent all damage from and effects of attacks done to this Pokémon", so they are now sugar for
`Shield{damage, effects}`. `fx_blocked(by, kind, src, q, s)` / `fx_ok` / `counters_ok` (adds Battle Cage) are
consulted by `slot_ok` (protected Pokémon are not legal picks of effects from attacks / abilities: gusts, counters,
energy discard / move holders and recipients, tool discard, `ShuffleOppBench`, `MultiplyCounters`,
`MoveCountersChoose`) and by every direct effect on the opponent's Active (Status, `KnockOut`, `OppSwitchOut`,
`OppNoRetreat`, `WeakenDefender`, `LockDefenderAttack`, `DefenderCostUp`, `DiscardOppEnergy`, `CountersPerHand`,
`OppStatus` from abilities). The source kind comes from the effect list (`fx_kind(EffRef)`: attack lists /
ability list 1 / everything else = Trainer, never blocked). `PassiveImmune` now works in any position (the texts say
"done to this Pokémon"). `PassiveBenchShield` became `{damage, effects, filter}` (Shaymin re-encoded with
`filter: {rule_box: false}`); `ignore_fx_all` targets ignore bench shields but never the Tera rule.

**F09**: no `hp_bonus` cache (deviation): `Game::hp(pool, q, s)` (signature changed from `&Slot`) adds energy
`hp_bonus` and `PassiveHp` on the fly behind `Pool.feat.hp_mod`; the per-step KO scan now skips undamaged Pokémon,
which more than pays for it. `TeamReduceNext` = `Player.team_red_{turn,amt,ref}`. Galvantula is not in the pool.

**F08**: `PassiveSurvive{full_hp_only, coin}` and (deviation) a Tool op `ToolSurvive{full_hp_only, discard_after}`
instead of a `survive` card field — Tool effects already have their own list and holder rule.

**F24**: records `uid | 0x100·was_active` (deduplicated, 6 max) are queued by `deal_attack_damage` and resolved in
attack pass 2 (after pass-1 effects, before Boomerang and KOs): per record the Tool's and every Energy's `on_damaged`
(list id `ON_DAMAGED_LIST = 251`, default `active_only`), the `OnDamaged` ability (`active_only`, `ko_only`; list 1, so
Ability-effect prevention applies), then `RetaliateNext`. Each source runs through `run_effects`, so a trigger may
pause (`MoveAttackerEnergyToBench`: the holder's owner picks the attacker's card, then the attacker's Benched
recipient) and the attack resumes at the next source. The attacker is found by uid (it may have switched out).

**F20**: `attack_cost(q, s, i) -> (cost, any_less)` / `attack_missing(q, s, i)` (tries every symbol for "1 Energy of
any type less"); used by `legal_attacks` and the bots (payability, Torment hint, best Bench). `retreat_cost_of`
applies Stadium set → +Gemstone / debuff → Tool reductions. Gated by `feat.cost_mod` / `feat.retreat_mod`.

**F21**: `recount_mod` (behind `feat.energy_mod`) evaluates `provides_if` (holder filter / `other_special` / `cond`),
`provides_flex` (`Slot.flex_m/flex_n`, two pools, `missing_flex` tries both orders), `attach_only` (wrong holder →
discarded; also excluded from `Attach` actions and AttachChosen recipients) and the player's `PassiveEnergyBoost`.
**Design change:** instead of `recount_all` triggers at every Pokémon-set / stadium / lock change, the game-wide
inputs (`Player.e_boost`: the working PassiveEnergyBoost, `Player.e_more`: the prize comparison read by
`provides_if.cond`) are re-derived at the end of every `step` when `feat.energy_global`, and only a changed player is
recounted — exact at every decision point, no trigger list to keep in sync. Holder-only provisions are recounted by
the existing attach / remove / evolve / swap paths. `energy_units()` is shared with `bots::energy_helps`.

**F23**: `end_of_turn` runs first in `checkup` (behind `feat.end_turn`): `end_turn_discard` energy, then Tool `end_turn`
lists (`END_TURN_LIST = 252`); a pause is remembered in `Game.eot` (next slot) and `resume_pending` re-enters
`checkup`. Boomerang: `energy_discarded()` (now the single path for energy going to the discard pile from effects)
records the attacker's Boomerang cards; they are re-attached after pass 2 if the attacker is still in play.
`feasible()` now checks `Attach` from Discard / Hand (Powerglass's "you may" is skipped with nothing to attach).

**F22**: `Player.attacks_done`, `Game.attack_only`, `After::SecondAttack`: after the first attack's KOs and
promotions, `second_attack_ok` (same uid Active, 1 attack done, working `AttackTwice`) gives `Phase::Main` with only
`Attack(i)` / `EndTurn` legal (`legal_attacks`). The heuristic always attacks (Attack scores above EndTurn).

**Tool / Energy holder filter (Round-2 leftover).** One card-level field `holder` instead of per-op holder fields:
`tool_effects()` returns nothing while the holder doesn't match, so `ToolHp`, `ToolDamage`, `ToolCost`,
`ToolReduce`, `ToolSurvive`, `ToolRetreat*` and `on_damaged` all honour it (also `bots::tool_mods`).

**Pool flags** are grouped in `Pool.feat` (`fx_shield, hp_mod, cost_mod, retreat_mod, on_damaged, end_turn,
energy_mod, energy_global, survive, attack_twice, boomerang, no_bench_counters`). `Game` is 2.7 KB (Slot 104 B).

**Data**: 42 Pokémon, 17 Trainers and 10 Energy re-encoded (incl. Reversal / Double Turbo, which are not in the
Standard pool). `build_pool.py`: new ENGINE_KEYS (`holder, active_only, hp_bonus, prevent_effects, provides_if,
provides_flex, attach_only, end_turn_discard, boomerang, damage_minus, end_turn`), ability keys `active_only, ko_only`,
attack key `free_if`; fix: "Basic X Energy" printings provided Colorless (now their type; no tournament deck uses them).

**Performance** (`ptcg bench --games 40000`, random, 1 core): before 17.4k / 16.7k / 17.9k games/s (median 17.4k),
after 17.7k / 17.2k / 18.6k (median 17.7k); the synthetic bench pool sets none of the new flags.

**Left for Round 4**: F25 (attack copying: N's Zoroark ex, Slowking, Mew ex, TR Mimikyu, Ethan's Sudowoodo, Zoroark),
F26 (Forest of Vitality, Dwebble, Eevee, Eevee ex, Salvatore, Grand Tree, Strange Timepiece), F27 (Area Zero Underdepths).

---------------------------------------------------------------------------------------------------

## Implementation notes (Round 4)

Implemented: F25, F26, F27, plus the Round-4 needs of the encoding agents' cards (`needs-R4`). Tests:
`tests/features.rs` (end of the file, synthetic pool `SYN4`, a Round-4 fuzz, a heuristic/greedy smoke test, real-card
tests). Language: `EFFECTS.md` ("FEATURES.md Round 4 additions"). A temporary 6,000-game random fuzz over every real deck
with debug assertions (determinize every 3rd decision, card conservation, no single-option decision) passed
(295k decisions, 142 copy choices, 93k steps with a Bench above 5) and was removed again.

**F25 (attack copying) as built.** `CopyAttack{from: OwnBench|OppActive|OppInPlay|MillTop|OppTop, filter, look,
optional}` is pass 0 (bit in `AttackDef.pass0`). It fills `Game.copy_src` (≤ 10 cards, deduplicated) and opens a
`PickOpt` over their attacks (`Game::copy_option(k)` enumerates them deterministically: no option payload array is
stored, the cards are). Not offered: attacks that copy (depth 1), attacks whose `Require`s fail for the attacker,
attacks locked by name. `start_copy` re-targets `AttackCtx.card/atk` and restarts the interpreter at pass 0 / idx 0
with the copied base damage; the attacker (`AttackCtx.attacker`, used for W/R, shields, `TurnPrizeBonus` —
**fixed**: it read `atk.card`) is unchanged, the cost is never paid. Nothing to copy / declined → `af::FAIL`.
OppTop (Persian ex) shuffles the revealed cards back at once (the options are the stored cards, so determinize can't
change them). Memory Helix: `Action::Attack(ATK_BENCH | b << 3 | j)` (codes ≥ 0x80) for each distinct Benched card,
paid by the Active through `attack_missing_of / attack_cost_of(card)` (F20 modifiers of the payer apply);
`Game::attack_of(code)` decodes. Memory Dive (Relicanth): `ATK_PREV | k << 3 | j` (0x40..0x7f) for the cards under the
Active. **Design change:** instead of hashing names into `atk_lock`, a lock from a copied attack is one per-player
record (`Player.clock_uid/card/idx/turn`), and `copy_locked` compares names against it and against the printed
attacks locked in `atk_lock`. `Player.last_atk_def` (the card whose attack was used) feeds `UsedAttackLastTurn`.
Bots: `attack_estimate(card, j, depth)` (a copying attack = its best option; milled / revealed: flat 40), hint = the
best-estimated option.

**F26 (evolution rules).** `Game::can_evolve(q, s, card)` replaces the inline check: `evolve_lock_turn`,
`Slot.no_evolve_turn` (new: set by devolving), name relation or `PassiveEvolvesInto`, then the normal timing or
`PassiveEvolveEarly` or a Stadium `EvolveAnytime` (not on the player's first turn; chaining Basic → Stage 1 → Stage 2
the same turn is allowed, as with Forest of Giant Plants). `EvolveFromDeck{target: Self|Sel|Choose, from: Deck|Hand,
filter, n, where, pokemon, ignore_turn}`: Choose = PickSlot (min 0) then the card pick (`Dst::Evolve`, the existing
Rare Candy destination; PickRule `evolve_onto`), repeated up to n different Pokémon (marks in `mhits`); X = evolved,
Sel = them. **Deviation (`chain`):** Grand Tree is three composable effects (`Choose` Stage 1, `SkipUnless XGe 1`,
`Sel` Stage 2 with `ignore_turn`). **Rules reading:** effects that evolve (attacks such as Ascension, Salvatore, Pidove,
Phantump) are not bound by "can't evolve the turn it was played / on your first turn" (those restrict playing an
Evolution card from hand); Salvatore's text exempts set-up / this-turn Pokémon explicitly, so it ignores the
first-turn rule too (§F26 had kept it). `Devolve{side, target: Target|Choose|Active|All, filter, any_number, dest}`:
`PickAmount` for "any number" (Strange Timepiece, Trainer target `OwnEvolved`), clears Special Conditions and
attack effects, sets `no_evolve_turn`; a KO from the lower HP is the normal mid-turn / after-attack KO check.
Palafin: trigger `OnToBench` / `OnToActive` (Yanmega) recorded by `swap_active` / promotion as `Game.down_uid/up_uid`
and resolved at the end of the action (once per turn per Pokémon); Palafin ex `PlayOnlyBySwap` blocks hand and deck
evolution. Exeggcute: attack marker `FirstTurnAttack`.

**F27 (8-slot Bench).** `MAX_SLOTS = 9`, `BENCH = 5`; `Game::bench_max(q)` / `bench_room(q)` replace every hard-coded 6
(setup, PlayBasic, Search to Bench, `BenchSpace`, `put_in_play` capacity); `mhits`, `ko_cards` (and `ko_by_atk: u16`)
sized to 9; the per-ability "seen" arrays in `attack_damage` were indexed by slot (would have overflowed). Shrink rule:
`check_bench` at the end of every action while the phase is Main (after KOs / promotions, so a player who lost its last
Tera discards right after the KO is resolved, at the latest at the start of the next turn): `PickSlot` with
`Purpose::BenchDiscard` over the own Bench, one Pokémon (and its cards) per decision until it fits;
`Game.bench_first` = the owner of the Stadium that last left play goes first. PickSlot codes (side << 4 | slot) fit.

**Also added** (cards that needed them): `Action::HandAbility(h)` + trigger `InHand` + `BenchSelfFromHand`
(Talonflame ex), `MoveEnergy.one_target`, `PerTypeEnergyAll.also`, Search `rest: ShuffleBottom`, cond `SelfHpLeftLe`,
`PerBenchWithEnergy` (Armarouge), `DefenderVulnerableNext` (Stunfisk; `Slot.vuln_turn/amt`), `OppTrainerCoinNext`
(Seismitoad Quaking Fist: a tails Trainer is discarded but counts as played). Feature flags `Pool.feat.bench_size,
evolve_mod, bench_attacks, hand_ability, to_bench`.

**State:** Slot 104 → 110 B, Player 1.68 KB, Game 2.7 → 3.5 KB. **Performance** (`ptcg bench --games 40000`, random,
1 core, interleaved with the pre-Round-4 binary, 9 runs each): base median 14.8k games/s, after 14.7k (the machine is
noisy: 13–16k); identical decisions/game (trajectories unchanged for pools without the new cards).
