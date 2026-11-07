# Card effect language

Cards are JSON. Effects are lists of `{"op": ...}` objects, run in order by the
engine (`src/engine.rs`). The types are defined in `src/cards.rs` (`Effect`, `CardFilter`, `Cond`).

**Workflow for real cards:**
1. Write the effect into one of these files:
   - `data/effects/trainers.json` (by card name);
   - `data/effects/energy.json` (by name);
   - `data/effects/pokemon.json` (by printing id or name: `{"attacks": {"Attack Name": {"effects": [...]}}, "ability": {"effects": [...]}}`).
   - more override files are merged after these, in file-name order (later files win): `data/effects/trainers/*.json`,
     `data/effects/energy_new*.json` then `data/effects/energy/*.json`, `data/effects/pokemon/*.json`.
     `build_pool.py --only FILE` merges just FILE from the group it belongs to.
2. Run:

   ```bash
   python -I tools/build_pool.py
   ```
3. Run:

   ```bash
   cargo test --release
   ```

Stats (HP, type, weakness, resistance, retreat, costs, base damage, stage, ex/Mega/Tera/ACE SPEC) are imported automatically. Only the text needs writing. Add `"approx": "what differs"` when the encoding is not exact.

## Card filter (`filter`)

All given fields must match:

| Field | Values |
|---|---|
| `kind` | `Pokemon`, `Trainer`, `Item`, `Supporter`, `Tool`, `Stadium`, `Energy`, `BasicEnergy`, `SpecialEnergy`, `PokemonOrBasicEnergy`, `PokemonOrSupporter`, `ItemOrTool` |
| `stage` | `0`, `1`, `2` |
| `evolution` | true/false |
| `max_hp` | number |
| `rule_box`, `ex`, `tera`, `mega` | true/false |
| `type`, `not_type` | `Grass` … `Colorless` (a Pokémon's type, or the type a basic energy provides) |
| `owner` | `"Team Rocket"`, `"N"`, `"Lillie"`, `"Hop"`… (the name prefix before `'s`) |
| `name`, `not_name` | exact card name is / is not this (`"Duskull"`, `"Pecharunt ex"`) |
| `name_has` | the card name contains this text (`"Team Rocket"`, `"Colress"`) |
| `ability`, `not_ability` | the Pokémon's Ability name is / is not this (`"Hide 'n' Sneak"`) |
| `has_ability` | the Pokémon has (true) / has no (false) Ability |
| `types` | the type is one of these: `["Psychic","Metal"]` |
| `future`, `ancient` | true/false (tags) |
| `ability_kos_self` | the Pokémon's Ability Knocks Out its own Pokémon (Damp) |
| `evolves_from` | an Evolution Pokémon that evolves from this name |

## Conditions (`cond`, used by `Require`, `RequireNot`, `SkipUnless`, `SkipIf`, `FailUnless`, `CantAttackUnless`)

`{"c": X, ...}`, where X is one of:
- `MyPrizesEq{n}`, `MyPrizesLe{n}`
- `OppPrizesEq{n}`, `OppPrizesLe{n}`
- `MorePrizesThanOpp`
- `KoLastTurn`
- `LastCardInHand`
- `TargetIsType{etype}`
- `HaveTera`
- `OppBenchGe{n}`
- `ActiveEnergyGe{n}`
- `MyDeckGe{n}`: my deck has at least n cards
- `ActiveMatch{filter}`: my Active Pokémon matches
- `BenchHas{n,filter}`: at least n of my Benched Pokémon match
- `AllInPlay{filter}`: every Pokémon I have in play matches
- `MyFirstTurn`: it is my first turn of the game (turn 1 going first, turn 2 going second)
- `WentFirst`
- `OppActiveCountersEq{n}`: the opponent's Active has exactly n damage counters
- `OppDiscardHas{n,filter}`
- `PlayedSupporter{filter}`: I played a Supporter matching `filter` from my hand this turn
- `SelfMovedUp`: this Pokémon moved from my Bench to the Active Spot this turn (retreat, switch, promotion)
- `SelfHealed`: this Pokémon was healed (by at least 10) this turn
- `SharedTypeInPlay`: a Pokémon of mine in play has the same type as one of the opponent's
- `AllyAttackedLastTurn{filter}`: another Pokémon of mine matching `filter` used an attack during my last turn
- `UsedAttackLastTurn{name}`: this Pokémon used the attack `name` during my last turn
- `SelfHasCard{filter}`: an energy or tool attached to this Pokémon matches
- `SelfHasStatus`: this Pokémon is Active and has a Special Condition
- `StadiumIs{filter}`
- `StadiumMine`: a Stadium is in play and I played it ("If you have a Stadium in play", Dhelmise Earthen Power).
  `StadiumInPlay` (below) is "if a Stadium is in play" (either player's).
- `ToolInPlay`: a Pokémon Tool is attached to a Pokémon in play (either player's; Tool Scrapper).
- `XGe{n}`: the X register is at least n. X = the number of cards picked by the last card / energy
  decision of this card, ability or attack (e.g. how many were discarded or attached).
- `SelHasActive`: the Sel register (the Pokémon picked so far by this card / ability / attack) contains my Active.

- `{"op":"Require","cond":…}`: the card / ability / attack can only be used if true.
- `{"op":"RequireNot","cond":…}`: … only if false.
- `{"op":"SkipUnless","cond":…,"n":k}`: if false, skip the next k effects.
- `{"op":"SkipIf","cond":…,"n":k}`: if true, skip the next k effects.

Conditions are read in order, when reached. Inside attacks, see "Attack order" below.

## Effects

**Drawing and hands**
- `Draw{n}`
- `DrawUntil{n}`
- `DiscardHandDraw{n}`
- `ShuffleHandDraw{n}`
- `OppShuffleHandDraw{n}`
- `BothShuffleDraw{me,opp}`
- `OppHandBottomDraw{n}`
- `OppDiscardTo{n}`: the opponent picks the cards they discard until they have n

**Search (a real decision for the player, also inside attacks)**
- `Search{n, filter, from, look, dest}`: pick up to n cards one at a time (the player may stop):
  - `from`: `Deck` (default), `Discard`, `Top`/`Bottom` (+ `look` = how many cards), `Hand`, `OppHand`
    (the opponent's revealed hand);
  - `dest`: `Hand` (default), `Bench`, `Deck` (shuffle in), `Discard`, `Top` (on top after the shuffle,
    first pick on top), `Bottom` (on the bottom, in pick order), `AttachChosen` (attach each pick to one of
    my Pokémon picked right after it), `AttachSel` (attach to the first Pokémon in Sel).
  - Destinations belong to the owner of the zone searched.
- Several `Search` effects in a row are fine (Dawn, Secret Box).

**Targeted (the Trainer's target is a decision; at most one targeted effect per card)**

| Effect | Target |
|---|---|
| `Gust` | opponent's Bench |
| `CoinGust` | opponent's Bench |
| `GustAndSwitch` | opponent's Bench; then the player picks the own Benched Pokémon to switch in |
| `Switch` | own Bench |
| `Heal{amount}` | own damaged Pokémon |
| `OppEnergyDiscard{coin?,special_only?}` | opponent's Pokémon with energy; then the player picks the energy card |
| `MoveBasicEnergy` | own recipient; then the player picks the source Pokémon and the basic energy card |
| `RareCandy` | own Basic with a matching Stage 2 in hand; then the player picks the Stage 2 card |

**Energy acceleration** (the player picks each energy card, then its recipient; "up to n")
- `AccelFromDeck{etype,n}`
- `AccelFromDiscard{etype,n,bench_only?,recipient?}` (`recipient`: the receiving Pokémon's type)

`etype: Colorless` means any basic energy.

**This turn**
- `TurnBonus{amount, vs_ex?, etype?, no_rule_box?}`: attacks do +amount to the opponent's Active.

**Tools (passive, attach to a Pokémon)**
- `ToolHp{amount}`
- `ToolDamage{amount,vs_ex?,no_rule_box?}`
- `ToolRetreat{n}`
- `on_damaged` triggers (below)

**Stadiums (passive while in play)**
- `StadiumHp{amount, filter}`
- `NoTools`
- `NoAbilities{filter}`
- `BenchPenalty{amount, filter}`

**Energy fields**
- `provides: [types]`
- `provides_any: n` (units of any type)
- `any_if_basic: true` (Prism)
- `on_attach: [effects]` (target = the Pokémon it was attached to: `PromoteTarget`, `Search`, `Draw`…)
- `optional: true`: the on_attach effects are "you may" (the player answers Yes/No first)
- `on_damaged: [effects]` (`DamageAttacker{amount}`, `Draw{n}`, …; Round 3 below)

**Attacks**
- Damage modifiers:
  - `CoinDamage{flips,per}`
  - `CoinOrFail`
  - `PerEnergy{per}`
  - `PerOppEnergy{per}`
  - `PerBench{per}`
  - `BonusIfDamaged{amount}`
- Side effects (energy / target picks are the attacker's decisions):
  - `Status{status}`
  - `CoinStatus{status}`
  - `SelfDamage{amount}`
  - `Snipe{amount}`
  - `SpreadBench{amount}`
  - `HealSelf{amount}`
  - `DiscardSelfEnergy{n}`
  - `DiscardOppEnergy{n}`
  - `CantAttackNext`
- Attacks may also use draw and accel effects.

**Card fields**
- `discard: n` (cost to play; the player picks the n cards before the card resolves)
- `first_turn: true` (Supporter usable on turn 1) or `"if_first"` ("If you go first, you may use this card
  during your first turn"; in practice the same, since turn 1 is always the first player's)
- `tags` (`ex`, `mega`, `tera`, `ace_spec`, `rule_box`, `ancient`, `future`)
- `prizes` (override)

## Pokémon (`data/effects/pokemon/*.json`)

```json
{
  "sv6-130": {
    "attacks": {"Phantom Dive": {"effects": [{"op": "DistributeCounters", "n": 6, "where": "Bench"}]}},
    "ability": {"trigger": "Activated", "effects": [ ... ], "approx": "optional: what differs"}
  }
}
```

- The key is the card's id (`data/real_cards.json` `id`).
- Attack names must match exactly. Base damage is imported from the printed number. Override it with `"damage": N`. For "N×" attacks, set `"damage": 0` and add a Per… effect.
- Ability `trigger` is one of:
  - `Activated` (once per turn, the default);
  - `OnBench` (played from hand onto the Bench);
  - `OnEvolve` (played from hand to evolve);
  - `Passive`.
- Ability fields:
  - `"limit": "name"`: "You can't use more than 1 <this name> Ability each turn" (across all your Pokémon);
  - `"limit_group": "Last-Ditch"`: "… more than 1 Ability that has Last-Ditch in its name" (every ability
    whose name contains the text shares the limit); OnBench / OnEvolve triggers count when they resolve;
  - `"limit": "unlimited"`: "as often as you like during your turn";
  - `"optional"`: OnBench / OnEvolve abilities are "you may" by default (the player answers Yes/No);
    set `false` for a mandatory one.
- Inside an ability, `Require` conditions decide whether it can be used, and the ability's own Pokémon is the "target" (`SelfActive`, `SelfHasEnergy`, `KnockOutSelf`, `ShuffleSelfIntoDeck`, `AttachFromHand`).
- "You may" inside an effect list: `{"op":"Optional","n":k}` (below). Using an Activated ability is already the player's choice.

## Pokémon effects (in addition to the lists above)

**Damage counters** (no Weakness/Resistance; `where`: `Any`, `Active`, `Bench`)
- `PlaceCounters{n,where}`: on 1 of the opponent's Pokémon (player's pick).
- `DistributeCounters{n,where}`: "in any way you like": the player repeatedly picks a Pokémon and how many of
  the remaining counters go there.
- `MoveCounters{n}`: the player picks one of my damaged Pokémon, an opponent's Pokémon, and how many
  (0..n, "up to") counters move.
- `CountersPerHand{per}`: per × cards in my hand, onto the opponent's Active.

**Attack damage to a chosen target**
- `DamageAny{amount, where?, filter?}`: "N damage to 1 of your opponent's Pokémon" (player's pick). Weakness/Resistance apply to the Active only; Tera and shielded Benches can't be picked. Use with base damage 0.

**More damage modifiers**
- `BonusIfOppEx{amount}`
- `PerBenchBoth{per}`
- `PerEnergyBoth{per}`
- `CoinUntilTails{per}`
- `PerOppEx{per}`
- `PerOppPrizesTaken{per}`
- `PerMyBasic{per}`

**"During your opponent's next turn"**
- `OppItemLock`
- `OppNoRetreat` (the Defending Pokémon)
- `Protect` ("prevent all damage from and effects of attacks done to this Pokémon"; = `Shield{damage, effects}`)
- `CoinProtect` (the same on heads)

**Moving Pokémon and cards**
- `SwitchSelf` (attack; the player picks the Benched Pokémon)
- `SwitchOwn{filter}`: switch my Active with 1 of my Benched Pokémon matching `filter` (player's pick; abilities)
- `SelfToHand` (attack)
- `ShuffleSelfIntoDeck` (ability)
- `KnockOutSelf` (ability)
- `OppSwitchOut` (the opponent picks the new Active)
- `BenchFromDiscard{n,filter}`
- `SelfEnergyToHand{n}` (the player picks which attached cards)
- `AttachFromHand{etype}` (the player picks the energy card)
- `DiscardStadium`

**Passive abilities** (`"trigger": "Passive"`)
- `PassiveNoRetreatBasic`
- `PassiveBenchShield{damage?, effects?, filter?}`: my Benched Pokémon matching `filter` take no damage (default) /
  effects from the opponent's attacks (Shaymin = `{"filter":{"rule_box":false}}`, Rabsca = `{"effects":true}`)
- `PassiveCheckupCounters{n}`

**Ability conditions**
- `SelfActive`
- `SelfHasEnergy{etype}`
- plus all the conditions listed above (e.g. `KoLastTurn`)

## Round 2 additions

**Conditions now work inside attacks too**

`SkipUnless` is evaluated before the attack resolves, and `Require` makes the attack unusable. Use them with:
- `BonusDamage{amount}`, e.g. `[{"op":"SkipUnless","cond":{"c":"OppActiveEx"},"n":1},{"op":"BonusDamage","amount":90}]`.
- New conditions:
  - `SelfDamaged`, `SelfEnergyGe{n}`, `SelfHasSpecialEnergy`
  - `StadiumInPlay`
  - `OppActiveEx`, `OppActiveTera`, `OppActiveStage{n}`, `OppActiveEvolution`, `OppActiveType{etype}`, `OppActiveHasAbility`, `OppActiveDamaged`
  - `OppPrizesGe{n}`
  - `HandHas{n,filter}`, `DiscardHas{n,filter}`, `InPlayHas{n,filter}`
- Conditions read the attacker (attack) or the ability's Pokémon (ability) as "self".

**Scalers**
- `PerSelfCounter{per}`
- `PerOppCounter{per}`
- `PerOppBench{per}`
- `PerOppHand{per}`
- `PerTypeEnergyAll{per,etype}`
- `PerOppEnergyAll{per}`
- `PerDiscard{per,filter}`

**Next-turn defence**
- `ReduceDamageNext{amount}` (this Pokémon takes less)
- `WeakenDefender{amount}` (the Defending Pokémon's attacks do less, before W/R)

**Passives** (`trigger: Passive`)
- `PassiveReduce{amount}`
- `PassiveImmune{filter}` (on attacker, e.g. `{"ex":true}`, `{"has_ability":true}`)
- `PassiveBoost{amount,filter,self_only?,vs?}` (my attackers matching filter; `self_only`: only this Pokémon's
  attacks; `vs`: only against a Defending Pokémon matching, e.g. `{"has_ability":true}`)
- `PassiveWeakness{filter,etype}`: the Weakness of each of the opponent's Pokémon matching `filter` is now `etype`
  (copies don't stack)
- `CantAttackUnless{cond}`: this Pokémon can't attack unless `cond` holds

**Costs and misc**
- `DiscardFromHand{n,filter}`: an ability's discard cost (the player picks). Pair it with `Require` `HandHas`.
- `SelfStatus{status}`
- `MillOpp{n}`
- `HealAll{amount,where?}` (`where`: `Any` default, `Bench`, `Active`)
- `OwnActiveStatus{status}`: my Active Pokémon gets a Special Condition (trainers, abilities)

**Search inside attacks is a real choice**

Attacks pause for decisions (searches, targets, energy picks, "you may") and resume afterwards.

**Ability targeting**

In abilities, `Gust` / `CoinGust` / `GustAndSwitch` let the player pick the opponent's Benched Pokémon, and
`OppEnergyDiscard` lets the player pick the opponent's Pokémon and then the energy card.

## Round 1 additions (FEATURES.md F02–F17, F28)

**Every choice is the player's.** The engine never decides for a player: whenever the text says choose, "you
may", "up to", "1 of your…", "in any way you like", or a cost could be paid in several ways, the player gets a
decision (sequential single picks: `Pick` a card, `PickSlot` a Pokémon, `PickOpt` Yes/No / an amount,
`StopPick`). A decision with exactly one legal answer is applied automatically. Retreat costs, Trainer `discard`
costs, mulligan bonus draws, OnBench / OnEvolve "you may" and `OppDiscardTo` (the opponent decides) are all
decisions. Randomness (coins, shuffles, face-down Prizes) stays random.

**"You may"**
- `{"op":"Optional","n":k}`: the player answers Yes/No; No skips the next k effects. If the next effect can't be
  done (e.g. `DiscardSelfEnergy` with too few energy attached), it is declined automatically.
  Example (Metallic Hammer-style): `[{"op":"Optional","n":2},{"op":"DiscardSelfEnergy","n":3},{"op":"BonusDamage","amount":150}]`.

**Attack order**
- Pass 0 (before damage), in order: `SkipUnless` / `SkipIf`, `Flip`, `Optional`, `FailUnless`, the flags and every
  damage modifier (`BonusDamage`, `Per…`, `Coin…`). So `Flip` then `SkipUnless Heads` works.
- Then the damage to the opponent's Active (unless the attack failed).
- Pass 1, in order: every other effect (status, snipes, searches, energy moves, …).
- A `SkipUnless` / `SkipIf` on `XGe` / `SelHasActive` that guards a pass-1 effect is read in pass 1, after the
  effects before it.

**Attack effects**
- `FailUnless{cond}`: if false, the attack does nothing (it stays usable; unlike `Require`)
- `IgnoreResistance` (flag)
- `KnockOut{where}`: `OppActive` (default) or `BothActive` are Knocked Out (not damage)
- `PerEnergy{per,etype?}`: with `etype`, counts only that type's units on this Pokémon
- `PerInPlay{per,filter,side}` (`side`: `Me` default | `Opp`)
- `PerOppDiscard{per,filter}`
- `PerBenchCounters{per,filter}`: per damage counter on my Benched Pokémon matching `filter`
- `SpreadBench{amount,both?}`: `both` also damages my own Bench
- `CountersEach{n,both?,filter?}`: n counters on each opponent's (and with `both`, my) Pokémon matching `filter`
- `NoWeaknessNext`: during the opponent's next turn this Pokémon has no Weakness

## FEATURES.md Round 2 additions (F05–F16)

**New filter field / conditions**
- filter `ace_spec: true/false`
- `KoLastTurn{by_attack?}`, `KoLastTurnMatch{filter, by_attack?}`: `by_attack` = "Knocked Out by damage from an
  attack from your opponent's Pokémon" (not counters, not Pokémon Checkup)
- `BenchSpace`: my Bench has room

**Registers.** X = the count produced by the last counting effect of the resolving card / ability / attack (cards
picked by `Search`, `DiscardFromHand`, `Attach`, `DiscardEnergy`, `MoveEnergy`, `DiscardTools`; heads of `CoinCount`;
1 if `DiscardStadium` discarded one; cards moved by `HandToBottom`). Sel = the Pokémon picked (attach recipients, …).

**Search v2** — extra `Search` fields:

| Field | Meaning |
|---|---|
| `alt: filter` | a card also qualifies if it matches `alt` ("Grass Pokémon and Stadium cards in any combination") |
| `n_main`, `n_alt` | caps per pool (default `n`); `n` is the total |
| `exclusive: true` | after the first pick only the same pool qualifies (Brock's: "2 Basic or 1 Evolution") |
| `distinct_types: true` | no two picks of this search share a type (energy: the type it provides; Pokémon: its type) |
| `distinct_from_prev: true` | the type differs from every card searched earlier by this card / ability / attack (Crispin) |
| `min: k` | must pick at least k if possible |
| `rest: Shuffle \| Bottom \| Discard` | `from: Top`: the looked-at cards not taken are shuffled back (default), put on the bottom, or discarded |
| `dest: Attach` + `to: {filter, where}` | attach each pick to one of my Pokémon allowed by `to` (picked after each card) |
| `reveal` | the picks are shown to the opponent (default: when `filter` / `alt` restrict the search; cards from the discard always) |

`from: Hand, dest: Top` puts a hand card on top of the deck. `from: OppHand` (the opponent reveals their hand) with
`dest: Discard` (Eri, Claw of Darkness) or `dest: Bottom` (the opponent's deck: N's Purrloin).
The owner remembers cards put on top / at the bottom of their deck (`known_top`, `known_bottom`; `determinize` keeps them).

**Attach** (energy acceleration with player-chosen recipients)
- `{"op":"Attach","from":"Deck|Discard|Hand","n":2,"filter":{…},"to":{"filter":{…},"where":"Any|Bench|Active|Self"},"one_target":false,"distinct_targets":false,"per_x":0}`
  - each card is picked, then its recipient (`to` rules); `where: Self` = the effect's own Pokémon, no choice
  - `one_target`: the recipient is picked first, then up to n cards for it
  - `distinct_targets`: each Pokémon at most once (Janine's)
  - `per_x: k`: n = k × X (Kaleidowaltz after `CoinCount`)
  - afterwards X = cards attached, Sel = the recipients
- `Heal{amount, target: "Sel"}`, `PlaceOwnCounters{n, target: "Sel"}`: on the first Pokémon in Sel (e.g. "heal 30 from
  that Pokémon"); `SkipUnless SelHasActive` + `OwnActiveStatus` for "if you attached to your Active…"
- `CoinCount{flips}`: X = number of heads

**Hand choices**
- `DiscardFromHand{n, filter, min?, upto?, min_to_draw?}`: the player picks; `upto` = "up to n" (min 0 unless `min`);
  `min_to_draw: k` forces enough discards that the hand ends below k (Naveen); X = cards discarded
- `DiscardTo{n}` (me, my choice), `OppDiscardTo{n}` (the opponent's choice), `OppDiscardFromHand{n}` (the opponent picks
  n). Hand Trimmer = `[OppDiscardTo 5, DiscardTo 5]`.
- `DrawX{per}`: draw per × X; `DrawUntilInPlay{filter}`: draw until the hand has as many cards as I have matching Pokémon in play
- `HandToBottom{both?}`: shuffle the hand and put it under the deck (X = cards moved);
  `CoinDraw{heads, tails, both?, if_any?}`: each player flips and draws (Lucian: `if_any` = only if X > 0)
- `ReplacePrizes`: Prizes shuffled under the deck, the top cards become the new Prizes

**Energy discard / move** (each unit: the player picks the holder, then the card; for a move, then the recipient)
- `{"op":"DiscardEnergy","who":"Self|OwnAny|OwnBench|OwnActive|Sel|OppAny|OppActive|OppBench","n":3,"filter":{…},"min":0,"upto":false,"all":false,"dest":"Discard|Deck|Hand"}`
  (`Self` = the effect's own Pokémon, also written `Target` for a Trainer's target; `all` = every matching card, no choice)
- `{"op":"MoveEnergy","from":…,"to":"Self|OwnBench|OwnActive|OwnAny|OwnOther|OppOther","n":1,"filter":{…},"upto":false}`
  (`OwnOther` as `from` = my Pokémon other than this one, as `to` = other than the source; `OppOther` = another of the
  opponent's Pokémon)
- X = cards discarded / moved (cards, not energy units). `dest: Deck` shuffles.
- `PerX{per}`: attack damage + per × X. An X-producing effect followed later by a `PerX` resolves before the damage.
- `SwitchSelfIn` (ability): this Pokémon switches with my Active; later effects follow it

**Locks**
- attack: `LockThisAttackNext` ("during your next turn this Pokémon can't use <this attack>"),
  `LockDefenderAttack` (Torment: the attacker picks 1 of the Defending Pokémon's attacks), `OppEvolveLock`,
  `OppStadiumLock`; `DiscardStadium{opp_only?}` sets X = 1 if it discarded one
- passives: `PassiveOppCantPlay{filter, active_only?}` (Oceanic Curse `{"kind":"ItemOrTool"}`, ACE Nullifier `{"ace_spec":true}` with
  `Require SelfHasCard{filter:{kind:Tool}}`), `PassiveAbilityLock{side: Opp|Both, where: Active|All, filter, self_active?}`
  (Flutter Mane, Iron Thorns ex, Damp), `PassiveNoCounterMove` (damage counters can't be moved)
- Effects of attacks on a Pokémon (can't attack / retreat, protection, reductions, attack locks, no Weakness) end when
  it moves to the Bench or evolves.

**Prizes**
- `TurnPrizeBonus{n, attacker: filter}` (Briar): this turn, n more Prizes when the opponent's Active is KO'd by damage
  from an attack of a matching Pokémon of mine
- `ExtraPrizeIfKo{n}` (attack): n more Prizes per opponent's Pokémon KO'd by damage from this attack
- Tool / Energy field `"prize_reduce": {"n":1, "holder": {filter}?, "once_per_game": bool?}`: the opponent takes n fewer
  Prizes when the holder is KO'd by damage from an attack (Lillie's Pearl, Legacy Energy)

**Special Conditions**
- Stadium `NoStatus{filter, has_energy?}` (Festival Grounds), Energy field `"status_immune": {holder filter}` (Bubbly Water),
  passive `PassiveStatusImmune{statuses: ["Asleep"]}` (empty = all): can't be affected, and recovers at once
- `CureStatus` (the Trainer's target, if Active), `CureOne` (my Active: the player picks which condition),
  `SelfCure` (attack), `OppStatus{status}` (the opponent's Active, Trainers)

**Trainers**
- `"modes": [[effects…], [effects…]]` ("Choose 1:"): each mode is its own action (`Trainer(h, target | mode << 5)`)
- `GustChoose` (gust with a picked target, also inside Trainers after another target)
- target fields: `"target_where": "Active"`, `"target_min_energy": 3`, `"opp_target_filter": {…}`; a Trainer that cures
  may target a Pokémon with a Special Condition and no damage
- `DiscardTools{n, upto?, sides: Own|Opp|Both}`, `DiscardTargetTool` (target: opponent's Pokémon with a Tool or Special Energy)
- `ToHand` (target: my Pokémon and attached cards to hand), `ShuffleOwnBench` (attack)
- `SwapFromDiscard{filter}` (target: my unevolved Basic) / `SwapFromDeck{filter}`: the picked card replaces the Pokémon,
  everything else stays; `"play_pair": true` = "you must play 2 of this card at once"

**Stadium actions** — stadium field `"action": [effects…]`: once during each player's turn the player whose turn it is may
use it (`Action::StadiumAct`); `Require`s decide when. `EndTurn` ends the turn after the list (Lumiose City).

## FEATURES.md Round 3 additions (F18–F24)

**Damage pipeline.** Every piece of attack damage (the main hit, `Snipe`, `DamageAny`, `SpreadBench`, `DamageMulti`,
`ToTarget`) goes through one function, in rules order: the attack's damage (with its pass-0 scalers) → the attacker's
"+N" (Tool, `TurnBonus`, `PassiveBoost`, `StadiumBoost`; to the opponent's Active only) and "−N" on the attacker
(`WeakenDefender`, Energy `damage_minus`) → Weakness → Resistance (Active only) → unless the attack ignores effects on
that target: the defender's "−N" (`ReduceDamageNext`, `PassiveReduce(All)`, `ToolReduce`, `TeamReduceNext`) and
prevention (`Shield`, `PassiveImmune`, bench shields) → ≥ 0; then `PassiveCoinPrevent`, survive-a-KO, the
on-damaged queue. A Tera Pokémon on the Bench takes no attack damage (from any attack).

**Multi-target damage and counters (attacks; every target is the attacker's pick)**
- `ToTarget{where?: Any|Bench, per_target_counter?}` (pass 0): the attack's damage goes to the picked Pokémon
  instead of the Active (`per_target_counter`: + that much per counter on it). Raging Bolt `[PerEnergy 30, ToTarget]`.
- `DamageMulti{targets, amount, where?, distinct? (default true), ignore_wr?, ignore_fx_all?}`: `amount` to each of
  `targets` picks (`distinct: false`: the same Pokémon may be picked again, hits add up). W/R only on the Active.
  `ignore_fx_all`: not affected by any effects on the targets (Twin Shotels).
- `Snipe{amount, filter?}` (Zeraora: `{"ex":true}`), `DamageAny{amount, where?, filter?}`
- `MultiplyCounters{targets, factor}`, `ShuffleOppBench{targets}`
- `MoveCountersChoose{from, to, all?, from_filter?}` (`from` / `to` are `ESlot`s): `all` = all counters from 1 picked
  Pokémon to 1 picked Pokémon; otherwise 1 counter per (source, destination) pick until the player stops (Alakazam).
- `Heal{amount, target: "Choose"}`: heal 1 of my Pokémon (player's pick)
- condition `AnyUsedAttackLastTurn{name}`: one of my Pokémon used that attack during my last turn (Angelite)

**Effect immunity (effects of the opponent's attacks / abilities; damage is not an effect)**
- attack `Shield{damage?, effects?, attacker?: filter, coin?}`: during the opponent's next turn (Dig, Crown Opal
  `{"damage":true,"attacker":{"stage":0,"not_type":"Colorless"}}`); ends when the Pokémon moves to the Bench / evolves
- Trainer `ShieldTarget{damage?, effects?, attacker?}` on the target Pokémon of mine (Acerola's Mischief; target: any
  of my Pokémon; it stays when the Pokémon moves to the Bench)
- passives `PassivePreventEffects{from: ["Attacks","Abilities"], attacker?}` (Hide 'n' Sneak; Empoleon ex
  `["Attacks"]`; Milotic ex with `attacker: {"tera":true}` plus `PassiveImmune`), `PassivePreventEffectsAll{filter}`
  (Repelling Veil: my matching Pokémon), `PassiveBenchShield{effects:true}`
- Energy field `"prevent_effects": true` (Mist; Rocky Fighting Energy adds `"holder": {"type":"Fighting"}`)
- Stadium `NoBenchCounters` (Battle Cage): no counters on Benched Pokémon from the opponent's attacks / abilities
- `PassiveImmune{filter}` now protects this Pokémon in any position.
- What is prevented: Special Conditions, energy discard / move, every counter placement, `KnockOut`, gusts /
  `OppSwitchOut`, `OppNoRetreat`, `WeakenDefender`, `LockDefenderAttack`, `DefenderCostUp`, `ShuffleOppBench`, …;
  a protected Pokémon is not a legal pick for such effects.

**HP / damage passives**
- `PassiveHp{amount}`, Energy field `"hp_bonus": n` (with `holder`), `ToolHp` (honours `holder`)
- Stadium `StadiumBoost{amount, filter}` (Postwick), Tool `ToolReduce{amount, vs: filter, discard_after?}` (Sacred
  Charm, Payapa Berry), Trainer `TeamReduceNext{amount, filter}` (Iron Defender), passive `PassiveCoinPrevent`
  (Fezandipiti), Energy field `"damage_minus": n` (Double Turbo)
- Survive a KO: passive `PassiveSurvive{full_hp_only?, coin?}`, Tool `ToolSurvive{full_hp_only?, discard_after?}`

**Tool / Special Energy holder filter.** Card field `"holder": {filter}`: the card's effects (Tool effects,
`on_damaged`, `hp_bonus`, `prevent_effects`) apply only while the Pokémon it is attached to matches (Cynthia's Power
Weight `{"owner":"Cynthia"}`, Punk Helmet `{"type":"Darkness"}`, Hop's Choice Band, Sparkling Crystal).

**Triggers (resolved after the attack's effects, before KOs are processed)**
- Tool / Energy `on_damaged: [effects]` (only while the holder is the Active, unless `"active_only": false`)
- Ability `{"trigger":"OnDamaged", "active_only"?: true, "ko_only"?: false, "effects":[…]}` (Heatran, Maractus)
- attack `RetaliateNext{counters}` (Bouffalant, Mega Slowbro ex): counters on whoever damages it next turn
- trigger effects: `DamageAttacker{amount}` (counters on the Attacking Pokémon), `StatusAttacker{status}`,
  `MoveAttackerEnergyToBench` (Handheld Fan: the holder's owner picks the card and the recipient), `Draw{n}`

**Costs**
- attack field `"free_if": {cond}` (Gutsy Swing: ignore all Energy in the cost)
- passives `CostLess{attack?, n?, per?: "OppPrizesTaken"}` (Blood Moon), `CostSet{attack?, cost: [types]}` (Plasma Bane)
- Stadium `StadiumCost{delta, filter}` (Nighttime Mine), Tool `ToolCost{delta, symbol?: Colorless|Any, cond?}`
  (Counter Gain; Sparkling Crystal `Any` = 1 Energy of any type less)
- attack `DefenderCostUp{attack?, retreat?}` (Drum Beating)
- Stadium `StadiumRetreat{set, filter}` (N's Castle), Tool `ToolRetreatBoth{delta}` (Gravity Gemstone)

**Energy provision (Energy card fields)**
- `"provides_if": {"holder"?, "cond"?, "other_special"?, "provides"?, "provides_any"?}`: replaces the normal
  provision while it holds (Ignition, Neo Upper, Luminous, Reversal)
- `"provides_flex": {"n": 2, "types": ["Psychic","Darkness"]}`: n units, each one of the types (Team Rocket's)
- `"attach_only": {filter}`: can only be attached to matching Pokémon; discarded if the holder stops matching
- passive `PassiveEnergyBoost{filter, provides_each}` (Wild Growth: each matching energy provides that many units)
- `"end_turn_discard": true` (Ignition: discarded at the end of its owner's turn), `"boomerang": true` (re-attached
  after an effect of its holder's attack discarded it)

**End of turn / extra attack**
- Tool field `"end_turn": [effects]` (Powerglass): runs at the end of its owner's turn (target = the holder)
- passive `AttackTwice` (Festival Lead, with `Require StadiumIs`): after the first attack (and promotions) the same
  Pokémon may attack again (`Attack` and `EndTurn` are the only actions)

## FEATURES.md Round 4 additions (F25–F27)

**Attack copying (F25)**
- attack `CopyAttack{from, filter?, look?, optional?}`: the attacker picks 1 attack of a card from `from` and uses it
  as this attack. `from`: `OwnBench` (Night Joker `{"owner":"N"}`), `OppActive` (Foul Play, Metronome; Gemstone
  Mimicry `{"tera":true}`), `OppInPlay` (Skill Thief), `MillTop` (Seek Inspiration: discard my top card; copy only if it
  matches `{"kind":"Pokemon","rule_box":false}`), `OppTop` (Haughty Order: the top `look` cards of the opponent's deck,
  shuffled back; `optional`: "you may"). The copied attack's cost is not paid; damage and Weakness/Resistance use the
  attacker; its own effects (choices included) run normally; attacks that copy are not offered (depth 1); an attack
  whose `Require`s fail or that is locked by name is not offered. Nothing to copy: the attack does nothing.
  Put it last, after any `Flip` / `SkipUnless` (Try to Imitate: `[Flip, SkipUnless Heads n:1, CopyAttack]`).
- passive `PassiveUseBenchAttacks{filter?}` (Mew ex Memory Helix): the Active may use my Benched Pokémon's attacks,
  paying their cost (with cost modifiers) itself.
- passive `PassiveUsePrevEvoAttacks` (Relicanth Memory Dive): my evolved Active may use the attacks of the Evolution
  cards under it.
- "this Pokémon can't use <attack>" (`LockThisAttackNext`) after a copied attack locks the attack by name.

**Evolution (F26)**
- Stadium `EvolveAnytime{filter, into}` (Forest of Vitality: Grass into Grass the turn it was played, not on the
  player's first turn); passive `PassiveEvolveEarly` with `Require`s (Eevee `SelfActive`, Karrablast, Luxio);
  passive `PassiveEvolvesInto{filter}` (Eevee ex Rainbow DNA: `{"ex":true,"evolves_from":"Eevee"}`, from hand).
- `EvolveFromDeck{target: Self|Sel|Choose, from?: Deck|Hand, filter?, n?: 1, where?, pokemon?, ignore_turn?}`: put a
  card matching `filter` that evolves from the target onto it (no OnEvolve trigger). `Choose`: up to `n` different
  Pokémon of mine matching `pokemon` (in `where`), each picked then searched for; X = Pokémon evolved, Sel = them.
  Unless `ignore_turn`, the target can't have been put into play / evolved this turn, and not on my first turn
  (Grand Tree); attacks and abilities that evolve use `ignore_turn: true` (Ascension, Salvatore).
  Grand Tree: `action: [EvolveFromDeck{Choose, filter {stage:1}, pokemon {stage:0}}, SkipUnless XGe 1, EvolveFromDeck{Sel,
  filter {stage:2}, ignore_turn}]`.
- `Devolve{side?: Me|Opp, target?: Target|Choose|Active|All, filter?, any_number?, dest?: Hand|Deck|Discard}`: the highest
  Stage card (`any_number`: the player picks how many Evolution cards) goes to its owner's hand / deck; the Pokémon
  can't evolve again this turn, loses Special Conditions and effects of attacks. Trainer target `OwnEvolved` is inferred
  (Strange Timepiece, with `target_filter`).
- ability marker `PlayOnlyBySwap` (Palafin ex): can't be played from hand to evolve or evolved into from the deck;
  trigger `"OnToBench"` (Palafin Zero to Hero, with `SwapFromDeck`) / `"OnToActive"` (Buzzing Boost): when the Pokémon
  moves Active → Bench / Bench → Active during my turn (once per turn), after the effect that moved it.
- attack marker `FirstTurnAttack` (Precocious Evolution: usable on the first player's first turn).

**Bench size (F27)**
- Stadium `BenchSize{n, cond?}` (Area Zero Underdepths: `n: 8, cond: HaveTera`). A player with more Benched
  Pokémon than allowed discards one at a time (their choice, `Purpose::BenchDiscard`) until it fits; when the
  Stadium leaves play, the player who played it discards first. Checked at the end of each action in the main phase.

**Other**
- ability trigger `"InHand"` + `BenchSelfFromHand` (Talonflame ex Excited Dive: `Action::HandAbility(h)`).
- `MoveEnergy{…, one_target: true}`: every unit goes to the same recipient ("to 1 of your Benched Pokémon").
- `PerTypeEnergyAll{…, also: type}` ("each Fire Energy and each Lightning Energy"); Search `rest: "ShuffleBottom"`.
- cond `SelfHpLeftLe{n}` (Pidove: remaining HP ≤ n).

## Round 5 additions (FEATURES_R5.md F30–F57)

Each package documents its ops in its own sub-section below (P1 … P5 append under their heading only).

### P0: interface commit (F30, F41, F55)

**Strict loading (F55).** Every effect (`op`), condition (`c`), count (`k`), filter and card / attack /
ability object rejects unknown fields. The error names the card, the attack / ability, the op and the field:
`cards json: card X: attack "Bonk" > op Draw: unknown field `nn`, expected `n``.
Parts of the language that parse but belong to a later package (filter fields of F31, `Count` kinds other
than `Const` / `X`, conds `Cmp` / `SelfMatch` / `OppActiveMatch`) are a load error "… (not implemented yet)"
until that package lands. `tools/build_pool.py` also rejects override keys it would silently drop (a typo);
`--lax` keeps the old behaviour (warn and drop). The build lists every key a later override file replaces
(`warning: pokemon/new10.json overrides pokemon/new4.json for 3 key(s): …`).

**Attacks**
- `BeforeDamage{n}`: the next `n` effects resolve "before doing damage" (pass 0); e.g. `[BeforeDamage 1, Gust]`
  + base damage hits the new Active.
- `Gust` / `CoinGust` / `GustAndSwitch` inside an attack: the attacker picks 1 of the opponent's Benched Pokémon
  (a Benched Pokémon protected from effects of attacks is not offered). Before R5 they did nothing in attacks.
- An attack has at most 64 effects (load error above).
- `Optional` before `SelfEnergyToHand` / `DiscardSelfEnergy` / `DiscardEnergy` with `n >= 99` ("all"): offered
  when at least 1 card matches.

**Abilities**
- `"triggers": ["OnEvolve", "OnDamaged"]` (1 or 2 different triggers) instead of `"trigger"`: the ability fires on
  either (Flygon Sandy Flapping). `optional` (default true when one trigger is OnBench / OnEvolve) also applies to
  the `OnDamaged` trigger: the owner gets the YesNo.

**Special Energy `effects` (F41).** A Special Energy card may carry `"effects"` in the Tool vocabulary
(`ToolDamage`, `ToolReduce`, `ToolHp`, `ToolRetreat`, `ToolCost`, `ToolSurvive`, …); they apply while the holder
matches the card's `holder` filter (a NoTools Stadium turns off only Tools). A `discard_after` of such an op
discards nothing (it discards the Tool).
```json
"Voltaic Lightning Energy": {"provides": ["Lightning"], "holder": {"type": "Lightning"}, "effects": [{"op": "ToolDamage", "amount": 20}]}
```

**Search** `rest: "ShuffleBottom"` (R4): the looked-at cards not taken are shuffled and put on the bottom of the
deck (Grimsley's Move). `rest: "Keep"` / `"Top"` are F49 (P4).

**Declared for later packages (parse only; a load error until implemented):**
- filter fields (F31, stored out of line in `XFilter`): `damaged`, `counters`, `counters_ge`, `hp_left_le`,
  `hp_left_ge`, `energy_le`, `energy_ge` (Energy units), `has_energy`, `has_card`, `status` (`[]` = any),
  `retreat`, `retreat_le`, `retreat_ge`, `evolved_this_turn`, `position`, `resistance`, `not_owner`, `attack`,
  `name_in_play: Me|Opp`, `type_attached: "Self"`;
- `Count` (F32): a bare number or `{"k": Const|X|Hand|Deck|Prizes|PrizesTaken|PrizesTakenLastTurn|Discard|Bench|
  InPlay|EnergyCards|EnergyUnits|EnergyTypes|Tools|Statuses|Retreat|HpLeft|Counters|DamageTakenLastTurn|Sum, …}`
  with `side: Me|Opp|Both`, `where: Self|Active|Bench|All|Sel|Any`; `PassiveBoost.per: Count`;
- conds `{"c":"Cmp","a":Count,"op":"Eq|Ne|Lt|Le|Gt|Ge","b":Count}`, `SelfMatch{filter}`, `OppActiveMatch{filter}`.

### P1: counts, conditions, filters

Everything "declared" above is implemented except `Count` `DamageTakenLastTurn` (P2 damage memory) and the
`PassiveHp.per` multiplier (P2 `hp()`): both were load errors until the final pass (below), which enabled them.

**Filter fields (F31)** go into any filter object next to the card fields. In-play fields need a Pokémon in play
(matched against a card in a zone they fail): `damaged`, `counters` / `counters_ge`, `hp_left_le` / `hp_left_ge`
(remaining HP), `energy_le` / `energy_ge` (Energy **units** provided), `has_energy: Type` (an attached Energy
provides it; any-type units count), `has_card: filter` (an attached Energy or Tool matches), `status:
["Poisoned", …]` (Special Conditions are on the Active only; `[]` = any), `retreat` / `retreat_le` / `retreat_ge`
(current Retreat Cost), `evolved_this_turn` (evolved this turn **from its printed pre-evolution**: a Stage 2
put onto a Basic by Rare Candy does not count; every printed card says "evolved from X"), `position:
Active|Bench`. Card fields: `resistance: Type`, `not_owner: "Team Rocket"`, `attack: "Round"` (has an attack with
that name), `name_in_play: Me|Opp` (same name as a Pokémon that player has in play), `type_attached: "Self"` (the
Pokémon's type is a type of Basic Energy attached to the effect's own Pokémon). `Me` / `Opp` / `Self` are relative
to the player whose turn it is.

**Conditions**
- `{"c":"SelfMatch","filter":…}` (the effect's own Pokémon), `{"c":"OppActiveMatch","filter":…}`.
- `{"c":"Cmp","a":Count,"op":"Eq|Ne|Lt|Le|Gt|Ge","b":Count}`: `{"c":"Cmp","a":{"k":"Hand"},"op":"Eq","b":{"k":"Hand","side":"Opp"}}`.

**Counts (F32)** `{"k": …, "side": "Me"|"Opp"|"Both", "where": "Self"|"Active"|"Bench"|"All"|"Sel"}` or a bare
number: `Hand{filter, reveal}` (`reveal`: that hand becomes known, F29), `Deck`, `Prizes`, `PrizesTaken` (6 −
remaining), `PrizesTakenLastTurn` (Prizes that player took during their last turn), `Discard{filter}`, `Bench`,
`InPlay{filter, except_self}` (where default Any), `EnergyCards{pokemon, card}` (cards), `EnergyUnits{pokemon,
etype}` (units; with `etype` the units of that type + any-type units), `EnergyTypes{basic_only}` (distinct types,
Colorless not counted), `Tools`, `Statuses` (0–3), `Retreat`, `HpLeft`, `Counters`, `Sum{of: [Count, …]}`.
Write "Energy" as units and "Energy card(s)" as `EnergyCards`.

**Ops**
- `{"op":"CountX","count":Count}`: X = the count (0..255); before a later `PerX` it resolves before the damage:
  `[CountX{EnergyCards, side Opp, where All, card {kind SpecialEnergy}}, PerX 40]` (Diancie).
- `PerX{per}`: `per` may be negative (`damage 240, [CountX{EnergyUnits Opp Active}, PerX -60]`, Tinkaton);
  the damage never goes below 0.
- `CoinCount{flips: n|Count, until_tails, count: "Heads"|"Tails", who: "Me"|"Opp"}`: X = heads (or tails);
  `until_tails`: flip until tails, no cap (Wreak Havoc `[CoinCount{until_tails}, MillOpp{n 1, per_x}]`).
- `MillOpp{n, per_x}`: n × X cards. `MillBoth{n, count: filter}`: each player discards the top n cards of their
  deck; X = the milled cards matching `count` (Ground Burn).
- `CostLess{n, per: Count}`: n × count Colorless less (`per: "OppPrizesTaken"` keeps its n + count meaning);
  `CostLess{n: 99}` ignores all Colorless, also Colorless added by Stadiums / Tools / debuffs / `PassiveOppCost`.
- Passive `PassiveOppCost{delta, filter}`: attacks of the opponent's Pokémon matching `filter` cost `delta` Colorless
  more (each working copy adds; Antique Root Fossil with `Require SelfActive`).
- Attack field `"cost_if": {"cond": Cond, "cost": ["Darkness"]}`: the cost while the condition holds (Crawdaunt).
- Passive `PassiveHp{amount, per: Count}`: amount × count (enabled in the final pass, below).

**Bindings (F57a).** `ptcg::N_SLOTS`, `ptcg::BENCH_SIZE`, `Phase::index()`, `Action::parts()` /
`Action::from_parts()` (verb ids `state::VERBS`), `Action::trainer_target()` / `Game::trainer_target(pool, a)`,
`Agent: Send`, `AgentKind::make_send`.

### P2: damage pipeline, counters, Checkup

**Damage order** (`attack_damage`, also read by the bots): base + pass-0 scalers → the attacker's +N on the
opponent's Active (Tool / Energy `ToolDamage`, `TurnBonus`, `PassiveBoost` × `per`, `StadiumBoost`, `BoostNext` /
`BoostThisTurn`) → −N on the attacker (`WeakenDefender`, `damage_minus`, the opponent's `PassiveWeakenOpp`) →
Weakness (×2, ×`factor` under `PassiveWeaknessMult`; types from `PassiveTypes`, Weakness from `DefenderWeakness`)
→ Resistance → +N `DefenderVulnerableNext` / `SelfVulnerableNext` → unless the attack ignores effects
(`IgnoreEffects`, or the attacker's `PassiveIgnoreEffects`): the defender's reductions (`ReduceDamageNext`
(`attacker`), `PassiveReduce` (`attacker`), `PassiveReduceAll`, `ToolReduce`, `TeamReduceNext`, `StadiumReduce`)
and prevention (`Shield` (`max_damage`, team), `PassiveImmune`, bench shields, `ToolShield`, `PassivePreventIfGe`
on the amount after reductions, `PassiveReduceAll`/`StadiumReduce` `prevent`) → ≥ 0.

**Stacking.** Every working copy of a passive counts (two Garganacl: +60). An ability with `"no_stack": true`
("The effect of X doesn't stack", set by `build_pool.py` from the printed text) counts once per name. Applies to
`PassiveBoost`, `PassiveReduceAll`, `PassiveWeakenOpp`, `PassiveHpAll`, `PassiveCheckupCounters`, `CheckupExtra`.

**Live filters.** `has_ability` matched against a Pokémon in play is live: a Pokémon whose Ability is switched
off (ability-lock Stadium / passive) has no Ability (Cornerstone Mask Ogerpon ex vs an attacker under Iron Thorns
ex). `type` / `not_type` / `types` read `PassiveTypes`. A `has_ability` filter inside `NoAbilities` /
`PassiveAbilityLock` is a load error.

**Damage to my own Pokémon from my own attack (F34):** no W/R, no boosts, none of the defender's reductions or
prevention ("from the opponent's Pokémon"); the Tera Bench rule still applies. Survive effects don't apply.
- `SpreadBench{amount, side: Opp|Own|Both}` (`both: true` = Both). Centiskorch: `{"op":"SpreadBench","amount":30,"side":"Own"}`.
- `Snipe{amount, filter, side: Opp|Own}`: Own = the attacker picks 1 of its Benched Pokémon (a Benched Tera is no
  pick; no Bench: nothing).
- `DamageEach{amount, side: Opp|Own|Both (default Opp), where: Any|Active|Bench, filter, except_self, ignore_wr,
  coin, amount_per_x}`: one hit per matching Pokémon; the set is fixed before the first hit; W/R only on the
  opponent's Active; `coin`: one flip per Pokémon (damage on heads); `amount_per_x`: one hit of amount × X.
  ```json
  {"op":"DamageEach","amount":100,"where":"Any","filter":{"ex":true},"ignore_wr":true}
  ```

**Damage counters (F35)** — counters are not damage: no W/R, no boosts, no reductions, not stopped by
damage-only protection (Tera Bench rule, Flower Curtain, `Shield{damage}`), no on-damaged triggers, no
`atk_hit_turn` / damage memory. They are effects (`counters_ok`: Mist / Rocky Energy and attack Shields with
`effects` for attacks; Hide 'n' Sneak for attacks and Abilities; Battle Cage for the opponent's Bench).
- `PlaceCounters{n, where, targets (default 1), per_x}`: `targets` different Pokémon (fewer if fewer are legal),
  n counters each; `per_x`: n × X.
- `CountersToHp{hp, where: Active|EachBench}`: counters until the remaining HP is `hp` (each Benched Pokémon
  separately; ones already at ≤ hp and protected ones are skipped).

**Damage modifiers (F36)**
- Stadium `StadiumReduce{amount | prevent, filter, attacker}` (both players' Pokémon matching `filter`, attacks of
  the opponent's Pokémon matching `attacker`): Full Metal Lab, Granite Cave (`{"owner":"Steven"}`),
  Neutralization Zone (`prevent`, `filter {rule_box:false}`, `attacker {ex:true}`).
- Passives: `PassiveReduceAll{amount, filter, prevent, attacker, bench_only}` (`bench_only`: while the holder is
  Benched), `PassiveReduce{amount, attacker}`, `PassivePreventIfGe{n}` (Drednaw), `PassiveWeakenOpp{amount,
  attacker}` (with `Require SelfActive`: Pyroar; before W/R, to any of my Pokémon), `PassiveWeaknessMult{factor}`
  (both Actives), `PassiveIgnoreEffects` (Walking Wake ex: lockable, unlike the attack flag), `PassiveHpAll{amount,
  filter}` (my Pokémon), `PassiveTypes{types}` (replaces the type; W/R and type filters).
- Attacks: `DefenderWeakness{etype}` (until the end of my next turn), `BoostNext{amount, this_attack | attack:
  "Name"}` (my next turn; Watchog "base damage is 240" = `{"amount":160,"attack":"Hyper Fang"}`),
  `SelfVulnerableNext{amount}`, `ReduceDamageNext{amount, attacker}`, `Shield{damage, max_damage}` ("damage of N
  or less"), `Shield{damage, attacker, team: filter, while_active}` (C.O.D.E.: Protect: each of my Pokémon matching
  `team`; ends when the attacker is not my Active — it would come back if that Pokémon returned to the Active Spot
  during the same turn).
- Ability `BoostThisTurn{amount}` (Feraligatr, after `PlaceOwnCounters 5`): this Pokémon's attacks this turn.
- Tool / Energy `ToolShield{damage, where: Any|Active|Bench}` (Shadowy Darkness Energy: `holder {type:Darkness}`,
  `where: Bench`).

**Retaliation and damage memory (F37)**
- Pass 2 (on-damaged lists): X = the damage (/ 10) this attack did to that Pokémon (`XGe 24` = 240 or more).
- `RetaliateNext{equal: true}`: counters equal to the damage taken. `DamageAttacker{amount, per_x}`.
- `DiscardSource` (Tool / Energy list): discards that card if the previous `DamageAttacker` placed counters.
- Tool / Energy card fields `ko_only` (only when the holder is Knocked Out) and `attacker` (filter on the
  Attacking Pokémon), besides `active_only`. Deluxe Bomb, Tremendous Bomb, Amulet of Hope, Adversity Policy.
- OnDamaged ability `"watch": filter`: fires for any of its owner's damaged Pokémon matching (`active_only`: that
  Pokémon was the Active), not only itself (Spiritomb, Wishiwashi).
- `HealSelf{from_damage: true}`: heals the damage this attack did to the opponent's Active.
- Conds `KoByThisAttack` (read after the damage: a hit of this attack Knocked Out an opponent's Pokémon) and
  `WeakToAttacker` (the holder is weak to the Attacking Pokémon's type).
- `Count DamageTakenLastTurn` = damage / 10 taken from attacks during the opponent's last turn (evaluated; the
  `Count` loader guard is P1's).

**Pokémon Checkup (F38)**
- `Status{status, counters}` / `CoinStatus{…, counters}`: a Poisoning that places `counters` each Checkup
  (Tormenting Poison 4); a new Poisoning replaces it.
- Passive / Stadium `CheckupExtra{status?, n, side: Own|Opp|Both, filter, active_only}`: n more counters on the
  matching Poisoned / Burned Active (with `status`), else on every matching Pokémon (after the conditions).
  From Abilities they are Ability effects on the opponent's Pokémon (`counters_ok`), one per working copy.
- Froslass `PassiveCheckupCounters`: one placement per working copy; Hide 'n' Sneak and Battle Cage (opponent's
  Bench) stop them; my own Pokémon are always hit.
- Order: Poison (+ extra), Burn (+ extra, flip), Sleep, Paralysis, then Ability counters (turn player's first).
- `StatusChoose{options}` (attack): the attacker picks one of the listed Special Conditions (default all five).

**Coin re-flip (F53)** Tool `ToolReflip{once_per_turn}` (Backtrack Badge, `holder {type: Colorless}`): after the
holder's attack flipped coins before its damage, its owner may flip them all again (pass 0 restarts). Only when
every pass-0 effect is a scaler; coins flipped after the damage get no re-flip (weaker).

**Not done in P2:** `CountX`-based cards (Chesnaught, Orthworm, Kyurem, Mega Heracross: P1 `CountX`), in-play
filter cards (Klinklang, Aurorus, Garbodor, Carracosta, Hippowdon, Raichu, Bastiodon, Heavy Baton: P1 F31),
`Status{Confused, counters}` (Lanturn: the confusion damage is in `do_attack`), `OnCheckup` (Snorlax), `from_opp`
on prevention (no card needs it).

### P3: turn structure, triggers, locks

**Retreat modifiers (F44).** `retreat_cost_of` order: printed → Stadium `StadiumRetreat.set` → increases (Tool
`ToolRetreatBoth`, Drum Beating debuff, `PassiveRetreat` delta > 0) → reductions (`ToolRetreat.n`,
`PassiveRetreat` delta < 0) → "set" effects last (`ToolRetreat.set`, `PassiveRetreat.set`: "has no Retreat
Cost" wins over additions).
- passive `PassiveRetreat{delta | set, side: Me|Opp, where: Active|Bench|Any, filter, self_only, bench_only}`:
  the Pokémon of `side` (Me = the holder's owner) matching `filter`; `self_only`: only the holder itself;
  `bench_only`: only while the holder is on the Bench. The holder's `Require`s apply.
  ```json
  {"op": "RequireNot", "cond": {"c": "SelfEnergyGe", "n": 1}}, {"op": "PassiveRetreat", "set": 0, "self_only": true}   // Charmander Agile
  {"op": "PassiveRetreat", "delta": -2, "where": "Active", "bench_only": true}                                     // Toedscruel
  {"op": "PassiveRetreat", "delta": 1, "side": "Opp", "where": "Active", "filter": {"evolution": true}}            // Ariados Big Net
  ```
- passive `PassiveRetreatCoin` (Slimy Sliding): when the opponent's Active retreats they flip once (however many
  copies); tails, nothing is discarded, no switch, and the retreat for the turn is used.
- Tool / Energy `ToolRetreat{n, set, cond}`: `set` applies last; `cond` is evaluated with self = the holder.
  `[{"op":"ToolRetreat","n":1},{"op":"ToolRetreat","set":0,"cond":{"c":"SelfHpLeftLe","n":30}}]` (Rescue Board);
  Magnetic Metal Energy = `holder: {"type": "Metal"}`, `effects: [{"op": "ToolRetreat", "set": 0}]`.

**Locks (F42).** "Next turn" = the opponent's next turn (turn + 1) or my next turn (turn + 2).
- `OppSupporterLock` (attack / Trainer): the opponent can't play Supporters from hand next turn (Scream Tail ex).
- `SelfNoRetreatNext` (attack): during my next turn the attacker can't retreat (Slakoth, Skarmory). Ends if it
  leaves the Active Spot.
- `AttackLockNext{side: Me|Opp, filter}`: during that player's next turn their Active can't attack if it matches
  `filter` (read live, so it covers Pokémon that come into play; Electivire `side: Me`, Walrein `side: Opp,
  filter {energy_le: 2}`). Not an effect on one Pokémon: effect prevention doesn't stop it.
- `RetreatLockNext{side, filter}`: the same for retreating (Roxie's Performance, filter `{status: ["Poisoned"]}`).
- `LockThisAttackNext{until_leaves_active: true}`: the attacker can't use this attack again until it leaves the
  Active Spot (Gouging Fire ex); without the field: during my next turn (as before).
- `DefenderLock{attack, smokescreen, smokescreen_coins, attach_from_hand, end_turn_on_attach}` (attack; the
  Defending Pokémon during the opponent's next turn; prevented by effect prevention; ends when it moves to the
  Bench or evolves): `attack`: it can't attack; `smokescreen`: when it attacks its owner flips
  `smokescreen_coins` (default 1) coins, any tails = the attack doesn't happen (it counts as used; Confusion is
  flipped first); `attach_from_hand`: no Energy card from hand onto it (the Attach action and effects);
  `end_turn_on_attach`: attaching an Energy card from hand to it ends its owner's turn (Daydream).
  Blocking Stomp = `SkipUnless OppActiveStage 0` first.
- `DefenderTrap{counters}` (Electrified Incisors): during the opponent's next turn, each Energy card they attach
  from hand to the Defending Pokémon puts `counters` damage counters on it (through the trigger queue).
- passive `PassiveNoHeal{where: "OppActive"}` (Yveltal Life-Locked): the opponent's Active can't be healed by
  anything (not an effect of an attack: prevention doesn't apply).
- stadium `KeepConfusion` (Dizzying Valley): Confusion stays when the Active evolves or devolves.
- Trainer coin locks are R4's `OppTrainerCoinNext` (Quaking Fist).

**Delayed effects (F42).** `{"op":"Delayed","when":W,"n":N,"on":"Defending"|"Player"}`: the next `N` effects —
which must be the rest of the list (load error otherwise) — don't run now; they run for the same player at `W`:
`EndOfOppTurn` (end of the opponent's next turn, before Tool `end_turn` lists), `EndOfThisTurn`, `MyNextTurn`
(start of my next turn, after the draw). `on: Defending` (default): only if the Defending Pokémon is still the
opponent's Active and hasn't left the Active Spot or evolved since (nothing is recorded if the effect is
prevented on it at attack time). The effects are still effects of the attack when they run (a Pokémon protected
then isn't affected). Allowed in attacks and Trainer lists; at most 3 pending per player.
```json
{"op": "DiscardEnergy", "who": "Self", "all": true}, {"op": "Delayed", "when": "EndOfOppTurn", "n": 1}, {"op": "KnockOut"}   // Pinsir Slow Crunch
{"op": "Delayed", "when": "EndOfOppTurn", "n": 1}, {"op": "PlaceCounters", "n": 9, "where": "Active"}                    // Glaceon
```

**Event triggers (F43).** New ability triggers; the abilities are queued when the event happens and resolve
after the effect that caused it (FIFO, the turn player's first), re-checking that both Pokémon are still in
play and the ability works. `optional: true` → the owner gets a YesNo. `"active_only": true` → only while the
ability's Pokémon is the Active.
| trigger | fires when | event Pokémon |
|---|---|---|
| `OppAttachFromHand` | the opponent attaches an Energy card from hand to 1 of their Pokémon (Attach action, effects attaching from hand) | that Pokémon |
| `OwnAttachFromHand` | I attach an Energy card from hand | that Pokémon |
| `OppEvolveFromHand` | the opponent plays a Pokémon from hand to evolve (the Evolve action) | the evolved Pokémon |
| `OppActiveToBench` | during the opponent's turn their Active moves to the Bench | the Pokémon that moved |
| `AllyMovedUp` | during my turn my Pokémon matching the ability's `"watch_moved"` filter moves to the Active Spot (once per turn) | the new Active |

Trigger effects: `EventCounters{n}` (on the event Pokémon; ability-effect prevention applies), `EventHeal{amount}`,
`EventStatus{status}` (on the event side's Active: "their new Active Pokémon"). R4's `OnToBench` / `OnToActive`
cover "this Pokémon moves to the Bench / Active Spot during my turn" (Clawitzer, Palafin, Yanmega ex).
```json
"ability": {"trigger": "OppAttachFromHand", "effects": [{"op": "EventCounters", "n": 2}]}                                  // Gengar ex
"ability": {"trigger": "OppActiveToBench", "active_only": true, "effects": [{"op": "EventStatus", "status": "Confused"}]}  // Mismagius ex
"ability": {"trigger": "AllyMovedUp", "watch_moved": {"name": "Mega Latias ex"}, "optional": true, "effects": [{"op": "MoveEnergy", "from": "OwnBench", "to": "OwnActive", "n": 99, "upto": true}]}
```

**Attack legality (F47).**
- R4 attack marker `FirstTurnAttack`: usable during the first turn of the player going first (Raikou ex, Tapu Koko).
- passive `PassiveFirstTurnAttack` (Meloetta ex): every attack of this Pokémon is usable during that first turn.
- ability marker `SetupActiveAnyStage` (Cinderace Explosiveness): during setup the card may be put face down in
  the Active Spot (any stage, only as the Active). A Basic is still needed to avoid a mulligan.
- Tool attacks: a Tool card with `"attacks": [{"name", "cost", "damage", "effects"}]` and `"user": filter`: the
  Active holding it can use them (normal attack rules; the damage type is the attacker's).
  `Action::Attack(ATK_TOOL | j)` = attack j of the Active's Tool (`ATK_TOOL = 0x78`).
  ```json
  "Core Memory": {"user": {"name": "Mega Zygarde ex"}, "effects": [], "attacks": [{"name": "Geobuster", "cost": ["Fighting","Fighting","Fighting","Fighting"], "damage": 350, "effects": [{"op": "DiscardEnergy", "who": "Self", "all": true}]}]}
  ```
- Stadium field `"stadium_after": "Prism Tower"` (Ange Floette): it may be played during the same turn as that
  Stadium (only on top of it; its other rules are `Require`s).

### P4: removal, Prizes, hands, zones, hidden info

**Random cards of the opponent's hand (F33).** `{"op":"OppHandRandom","n":1,"dest":"Discard|Deck|Bottom","reveal":true}`;
`"until":5` = until they have 5 cards (Hand Trim), `"per_x":true` = X cards (after `CoinCount`). Uniform at random (not a
choice); `Deck` shuffles; `reveal` counts the card as seen (F29). X = cards moved. Not an effect on a Pokémon (no prevention).

**Knock Out / removal (F39).** A KO by an effect is not damage (no survival, no on-damaged triggers) but it is an effect
(a Mist Energy / Hide 'n' Sneak holder is skipped; Tera / damage-only shields don't stop it). Prizes as usual.
- `KnockOut` (R1: `where: OppActive | BothActive`) gains `where: Choose` (the player picks 1 of `side`'s Pokémon),
  `LeastHp` (the least remaining HP; a tie is a pick), `Each` (every matching one), `Attacker` (the Attacking Pokémon,
  from an `OnDamaged` trigger: Fainting Spell); `side: Opp|Own|Both` (default Opp), `filter`, `bench_only`, `except_self`.
- `{"op":"DiscardFromPlay","who":"OppActive|Self"}`: the Pokémon and its attached cards go to the discard pile (no Prizes).
- `{"op":"SelfToDeck","top":true,"discard_attached":true}` (top: the Pokémon card ends on top, its owner knows it).
- `SelfToHand{discard_attached}` (Assassin's Return: the attached cards are discarded).
- passive `{"op":"PassiveKoTo","dest":"Hand","by_attack":true}`: when this Pokémon is KO'd its Pokémon cards go to `dest`
  (attached cards: discard pile); with `"cards": filter` only the attached cards matching go there; with `"ko": filter`
  it applies to my KO'd Pokémon matching (not only this one). Prizes are still taken.

**Prizes (F40).** In `process_kos` every modifier is read while all KO'd Pokémon are still in play: printed (+ex / Mega),
the attack's extra Prizes, Tool / Energy `prize_reduce`, then
- passive `{"op":"PassivePrize","delta":-1|+1,"set":0,"side":"Me|Opp","ko":filter,"by":filter,"by_attack":true,
  "self_only":true,"by_self":true,"where":"Active|Bench","coin":true}`. `side: Me` (default): my KO'd Pokémon (`self_only`:
  this one) give the taker `delta`; `Opp`: my opponent's KO'd Pokémon give me `delta` more. `by`: the attacker matches;
  `by_attack`: KO'd by damage from an attack; `by_self`: by this Pokémon's attack; `coin`: on heads. A `set` wins.
  Ability field `"no_stack": true` = "the effect of X doesn't stack" (once per Knock Out per ability name; one coin).
- stadium `{"op":"StadiumPrize","delta":-1,"ko":filter,"by":filter,"by_attack":true}` (Legendary Summit). Floor 0.
- `{"op":"TakePrizes","n":1,"both":true}`: take Prizes like KO Prizes (the current player first); a player with no
  Prize left wins, both = a draw. `{"op":"WinGame"}`: the effect's player wins.

**Opponent-side actions and Search v3 (F46).**
- `{"op":"ByOpp","n":2}`: the next n effects are done by the opponent (their zones, their choices), then the list goes
  on (Meddling Memo `[ByOpp 2, HandToBottom, DrawX 1]`; in attacks too: Delibird, Banette).
- `Optional{"who":"Opp"}`: the opponent answers the YesNo; `"else": m`: No skips the n effects and runs the next m, Yes
  runs the n and skips the m (Lt. Surge's Bargain `[Optional{who Opp, n 1, else 1}, TakePrizes{n 1, both}, Draw 4]`).
- Search / Attach `from: OppTop | OppDeck | OppDiscard` (and R1 `OppHand`): the opponent's zone; what goes onto a Bench
  goes onto the zone owner's (their Bench size applies); the effect's player picks (Lure Out, Accompanying Flute).
  Search to Bench adds the benched Pokémon to Sel.
- Search `per_x: true` (n = X). Search `from: Bottom` honours `rest` (`Discard`: the bottom cards).
- `{"op":"UseTrainer","from":"OppHand|MillTop","filter":{"kind":"Supporter"},"optional":true}`: the player picks 1
  matching Trainer (its `Require`s met, no modes, no discard cost; a targeted one needs a target) and its effects run as
  this effect: a targeted op (Gust, Switch, Heal …) first asks for its target (the Trainer's own target rules; an
  opponent's Pokémon protected from the using attack's effects is not offered). The card stays where it is; it is not
  "played" (no Supporter for the turn). `MillTop`: the top card of my deck is discarded first.

**Hidden information (F49).** `Player.prize_up` (bit k = Prize k face up; both players know it; `public_cards` lists it).
- `{"op":"RevealOppHand"}`: the opponent's whole hand becomes known (F29 `known_hand`).
- `{"op":"PrizeFaceUp","optional":true}`: a random face-down Prize of mine turns face up for the rest of the game;
  X = 1 if one did (Crescent Purge `[PrizeFaceUp{optional}, PerX 80]`).
- `{"op":"PrizeHandSwap"}` (Bother-Bot): a random face-down Prize of the opponent turns face up, a random card of
  their hand is revealed, the player may have them switched (the new Prize stays face up).
- `{"op":"HandTopSwap"}` (Gumshoos): pick a hand card; it and the top card of the deck switch places.
- Search `rest: "Keep"`: the looked-at cards not taken stay where they are (Snack Seek: you may discard the top card).
- passive `{"op":"PassiveNoReturnToHand","side":"Opp"}` (Milotic): the opponent's Pokémon in play and attached cards
  can't be put into their hand (ToHand, SelfToHand, energy / Devolve to hand, PassiveKoTo to hand do nothing).
- `{"op":"OppShuffleDeck"}`.
- card field `"no_recover": true` (GAP-B, Neutralization Zone): the card can't be picked from the discard pile into the
  hand / deck.

**determinize (F56) / update_info (F57b).** `determinize` / `determinize_with` keep the opponent's known hand cards,
the opponent's deck window while the observer picks from it (and the whole deck for a full search), and face-up Prizes
(`Game::fixed_hidden`). `update_info` skips a player whose public cards / known hand / hand fingerprint is unchanged.

Not in P4 (yet): `PeekOppTop`, `LookPrize`, Search `all` / `any_stage` / `dest: Reveal`, `UseTrainer` of mode cards / cards with a discard cost.

### P5: attached cards, Trainers, fossils, small ops

**Trainer legality from public zones (F54, automatic).** An Item / Supporter (or one of its `modes`) can't be
played when every effect of its list (`Require` lines aside) acts on a public zone that has nothing for it:
`Search` / `RecoverEnergy` / `RecoverPokemon` / `BenchFromDiscard` / `SwapFromDiscard` / `Attach` /
`AccelFromDiscard` from my discard pile with no matching card, an `Attach` / `AccelFromDiscard` with no legal
recipient (a Tool needs a Pokémon without a Tool), a `Search{dest: Bench}` with a full Bench, `Heal{target:
Choose}` / `HealAll` with no damaged matching Pokémon, `DiscardTools` with no (unprotected) Tool, `DiscardEnergy`
/ `MoveEnergy` with no legal holder, `GustChoose` / `OppSwitchOut` with nothing to switch, `SwitchOwn` with no
matching Benched Pokémon, `DiscardStadium` with no (opponent's) Stadium. Any other effect (a draw, a deck search,
a coin flip, an `Optional` …) keeps the card playable; so does a deck search with nothing to find. Targeted
Trainers already need a legal target. The `Require` lines written for this before R5 still work (harmless).

**Heal v2 (F45)**
- `Heal{amount | full: true, target: "Choose", where: Any|Active|Bench, filter}`: heal 1 of my Pokémon the player
  picks among the damaged ones in `where` matching `filter` (Healing Fluff `full, where Bench`; Supportive Singing
  `amount 100, where Bench, filter {ancient}`). `Heal` (any target) sets X = 1 if it healed damage.
- `HealAll{amount | full, where, filter, side: Me|Opp|Both}`: every damaged matching Pokémon (`side: Both`: the
  opponent's too; healing their Pokémon is an effect: a Pokémon protected from my effects isn't healed). The healed
  Pokémon go into Sel (the first 4) and `SelAll`; X = Pokémon healed ("if you healed any damage": `SkipUnless XGe 1`).
- `DiscardEnergy{who: "SelAll", all: true}`: from every Pokémon of mine the last `HealAll` healed (Dachsbun ex).

**Antique Fossils: Items played as Pokémon (F48).**
```json
"Antique Root Fossil": {"play_as": {"hp": 60, "type": "Colorless", "no_retreat": true, "status_immune": true,
   "ability": {"name": "Primal Root", "trigger": "Passive", "effects": [{"op": "Require", "cond": {"c": "SelfActive"}},
   {"op": "PassiveOppCost", "delta": 1, "filter": {"stage": 0}}]}}}
```
- `play_as` takes any Pokémon card field (`hp`, `type`, `weakness`, `attacks`, `ability`, …) plus `no_retreat` (it
  can't retreat, whatever lowers Retreat Costs) and `status_immune` (it can't be affected by Special Conditions). The
  loader builds a twin Pokémon card (a Basic with the Item's name, so `"from": "Antique Root Fossil"` evolution lines
  work; never added by the deck builder). The Item itself gets no other effects.
- The Item is played like any Item (`Action::Trainer`; Item locks, Quaking Fist, `PassiveOppCantPlay` apply; not
  during setup) when my Bench has room: its twin goes onto my Bench. In play the slot holds the twin: every in-play
  rule sees a 60-HP Basic Colorless Pokémon (1 Prize). In every other zone the card is the Item again (after each step).
- `Action::DiscardFossil(slot)`: "at any time during your turn, you may discard this card from play" (with its attached
  cards, no Prizes; the owner promotes if it was the Active).
- `Search{dest: "Bench"}` may take a `play_as` Item (Fossil Quarry `filter {kind: Item, name_has: "Antique"}`); a
  Basic-Pokémon search (Nest Ball, Ultra Ball) can't.
- `PassiveOppCost{delta, filter}` (PRIORITY_PLAN GAP-A): attacks used by the opponent's Pokémon matching `filter` cost
  `delta` Colorless more (negative: less) while the passive works.

**"Before doing damage" Tool discards (F50).** `DiscardTools{who: ESlot, all: true}`: every Tool on those Pokémon, no
choice (effect prevention per Pokémon); X = Tools discarded. `who` overrides `sides` (also without `all`: a pick among
those Pokémon). With `BeforeDamage`: `[{"op":"BeforeDamage","n":1},{"op":"DiscardTools","who":"OppActive","all":true}]`;
Reforged Axe `[BeforeDamage 1, DiscardTools{who: Self, all}, FailUnless XGe 1]`; Zapping Short adds
`SkipUnless XGe 1` + `Status Paralyzed`.

**Attach / move v3 (F51)**
- `Attach{filter: {kind: Tool}}` attaches Pokémon Tools (only to a Pokémon without a Tool); Farfetch'd Impromptu
  Carrier `OnBench [Attach{from: Deck, n: 1, filter {kind: Tool}, to {where: Self}}]`.
- `Attach.each_target: true`: exactly 1 card to each legal recipient; no early stop while cards and recipients remain
  (Mud Stock, Reboot Pod; give `n` ≥ the most recipients).
- `MoveEnergy.all: true`: every matching card (`n` / `min` ignored); with `one_target` all go to 1 Pokémon (Castform
  Sunny Assist `{from: Self, to: OwnBench, one_target, all}`).
- Rule fix: a Special Energy's `on_attach` ("when you attach this card from your hand") also runs when an effect
  (`Attach{from: Hand}`, `AttachFromHand`) attaches it from the hand, once that effect list is done (`optional`: YesNo).

**Effect-source scopes (F52)**
- `PassivePreventEffects.from` also takes `"Items"` / `"Supporters"`: effects of the opponent's Items / Supporters done
  to this Pokémon are prevented (gusts, Energy / Tool discards, switches, counters, heals; their Pokémon targets aren't
  offered). `all_mine: true`: to all of my Pokémon (Rhyperior Wide Wall, with `Require SelfActive`).
- `PassiveAbilityLock{where: "Bench", bench_holder: true}`: only Benched Pokémon lose their Abilities, only while the
  source is on the Bench (Gastrodon Sticky Bind `side Both, filter {stage: 2}`).
- Tool `ToolStatusImmune{statuses?}` (empty / absent = all): the holder can't be affected and recovers at once
  (Ancient Booster Energy Capsule, with `holder {ancient}`).
- Energy `"boomerang": "Hand"`: discarded by an effect of its holder's attack while the holder matches `holder` -> into
  the hand (Nitro Fire Energy `holder {type: Fire}`).
- Not done: Rotom ex Multi Adapter (2 Tools), Legendary Trench (`HealMult`: `heal()` has no `Pool` and P3 edits it).

### Final pass (after P0–P5 merged; tests/r5_final.rs)

- `Count DamageTakenLastTurn` loads (its P1 loader guard was left in): Mega Heracross ex / Lycanroc
  `[{"op":"CountX","count":{"k":"DamageTakenLastTurn"}},{"op":"PerX","per":10}]`.
- `PassiveHp{amount, per: Count}` is multiplied in `hp()` (self = the ability's Pokémon): Conkeldurr
  `{"op":"PassiveHp","amount":40,"per":{"k":"EnergyUnits","where":"Self","etype":"Fighting"}}`, Brambleghast
  `per: {"k":"PrizesTaken","side":"Opp"}`.
- Event-trigger abilities (F43 `OppEvolveFromHand`, …) honour `no_stack`: one working copy per ability name triggers
  (Team Rocket's Ampharos Darkest Impulse).

### Final round C (tests/final_c.rs)

- Ability trigger `"MilledByOpp"` (Ferrothorn Startling Drop): during the opponent's turn this card is discarded
  from my deck by an effect of their attack, Ability, Item or Supporter (`MillOpp`, the opponent's part of
  `MillBoth`, a `Search` of my deck with `dest: Discard` or `rest: Discard`; not a Stadium, Tool or Energy, not my
  own effects). The card's ability effects run for me through the trigger queue after the effect that milled it
  (no ability lock applies: the card is in the discard pile). `{"trigger": "MilledByOpp", "effects": [{"op": "MillOpp", "n": 8}]}`.
- Ability trigger `"OnCheckup"` (Snorlax Good Sleep): runs during Pokémon Checkup after the Special Conditions
  (each player's after their Ability counters, the turn player first), its `Require`s decide; no choices inside.
  `[{"op":"Require","cond":{"c":"SelfMatch","filter":{"status":["Asleep"]}}},{"op":"HealFull"}]` = "if this
  Pokémon remains Asleep, heal all damage from it".
- `PassiveKoTo{…, "optional": true}` ("you may", Huntail Diver's Catch; needs `cards` and `dest: Hand`): the
  matching attached cards go to the discard pile with the KO, then (before any promotion) the owner answers Yes /
  No (`Purpose::KoToYes`, one question per KO'd Pokémon); Yes puts them into the hand.
- Passive `PassiveToolSlots{filter}` (Rotom ex Multi Adapter `{"name_has":"Rotom"}`): each of my Pokémon matching
  may have 2 Pokémon Tools (`Slot.tool2`; copies don't add up). Both Tools' effects, `on_damaged`, `end_turn`,
  `prize_reduce` and attacks apply (the second Tool's attacks are `Action::Attack(ATK_TOOL | 4 | j)`; a Tool has at
  most 4 attacks); attach legality, `Count Tools`, `has_card`, KO / removal / card counting see both. A Tool
  discard that hits a Pokémon with 2 different Tools asks which (`DiscardTools`: PickOpt after the Pokémon pick,
  the same Pokémon may be picked again; `DiscardTargetTool`: PickOpt). When the ability goes away (Knock Out,
  ability lock, …) the owner discards 1 of the 2 (`Purpose::ToolExcess`, PickOpt 0 / 1), checked after Knock Outs
  (before promotions) and at the end of every step; until then only the first Tool works.
- An attack's `Attach{to: {where: Self}}` attaches to the Attacking Pokémon wherever it is (Return Charge
  `[SkipUnless BenchHas 1 n:2, SwitchSelf, Attach{from: Hand, n: 2, filter: Basic Lightning, to: Self}]`: the
  switch first, so a "no Energy from hand onto the Defending Pokémon" lock is left behind with the Active Spot).
### Final round A (tests/final_a.rs)

- **Coin re-flip v2 (Backtrack Badge, `ToolReflip`).** Every coin batch of the holder's attack can be flipped
  again, before or after the damage. Before an attack effect that flips the attacking player's coins (`Flip`,
  `CoinDamage`, `CoinOrFail`, `CoinUntilTails`, `CoinCount` (`who: Me`), `CoinStatus`, `CoinGust`, `CoinProtect`,
  `CoinDraw`, `Shield{coin}`, `OppEnergyDiscard{coin}`, `DamageEach{coin}`), when the attacker has a working
  ToolReflip (holder filter, Tool not switched off, not used this turn if `once_per_turn`), the batch is flipped
  first and shown (`atk.cb` / `cb_n`, public); the attacker answers a YesNo: yes = those results are ignored and
  the batch flips new coins, no = the batch uses the shown coins. The batch is that effect plus the effects after
  it that only flip, test a condition or scale damage (pass 0: a "flip 2 coins" written as `Flip` / `SkipUnless`
  pairs is one batch; effects of the other pass are skipped over). Pass 0 may hold target picks before the coins
  (Tauros); pass-1 coins (after the damage) are covered. Declining one batch keeps the Badge for a later batch of
  the same attack. The Confusion coin and the opponent's coins are not "coins for the attack".
- `DiscardEnergy{…, per_x: true}`: n × X cards (Lugia ex `[CoinCount{until_tails}, DiscardEnergy{who: OppActive,
  n: 1, per_x}]`, no cap).
- `Status{status: "Confused", counters: n}` / `CoinStatus{…}`: this Confusion places n counters on tails instead
  of 3 (Lanturn `counters: 8`); a new Confusion replaces the amount (`Player.conf_n`).
- `ESlot` `"Attacker"`: the Attacking Pokémon, found by uid also after it left the Active Spot during its attack
  (`OnDamaged` triggers: Turtonator Shell Spikes `DiscardEnergy{who: Attacker}`; Ability-effect prevention applies).
- `{"op":"GustFilter","filter":{…},"optional":true}`: the player picks 1 of the opponent's Benched Pokémon matching
  `filter` and switches it in; `optional` = "you may" (StopPick). Ledian: ability `OnEvolve`, `"optional": false`,
  `[GustFilter{filter {hp_left_le: 90}, optional}]` (the YesNo and the pick are one decision).
- `ShuffleOppBench{targets, active: true}`: the opponent's Active may be picked too (Shiftry Reversing Gust); the
  opponent then promotes (no Pokémon left: they lose).
- `{"op":"BenchToHand"}` (attack): 1 of my Benched Pokémon (my pick) and all attached cards into my hand
  (Swoobat Happy Return; nothing while a PassiveNoReturnToHand works).
- `{"op":"DefenderKoPrizeNext","n":2}` (attack, Ribombee): during my next turn, if the Defending Pokémon is Knocked
  Out (by anything, while it is the Active: it must not have left the Active Spot or evolved since, like
  `Delayed{on: Defending}`), I take n more Prizes. Not during Pokémon Checkup (between turns).
- Stadium `{"op":"HealMult","factor":2}` (Legendary Trench): every heal of either player's Pokémon heals factor ×
  the amount (never more than the damage).
- Stadium `StadiumRetreat{delta, filter}` (`set` is now optional): the matching Pokémon's Retreat Cost is `delta`
  Colorless more / less, applied with the other increases / reductions (Paradise Resort `delta: -1`, Psyduck).
### Final round B (hidden information, reveals; tests/final_b.rs)

**What a player knows of the opponent's hidden cards.** `Player.peek_lo/peek_n/peek_c` (deck positions, counted
from the bottom, and the card ids there) and `Player.pz_seen/pz_c` (Prize positions). `fixed_hidden` (so
`determinize` and `determinize_with`) keeps a position only while the card there is still the one seen. A shuffle of
that deck ends the deck knowledge; draws / mills from the top drop the cards that left (a drawn card that was seen
becomes a known hand card, F29); cards put under the deck move the known positions up; a Prize that was seen and is
taken becomes a known hand card. Any change that isn't tracked makes the ids differ, so the knowledge is dropped
rather than kept wrong. The deck's owner learns nothing from the opponent looking.

- `{"op":"PeekOppTop","look":1}`: look at the opponent's top `look` cards (Mischievous Tentacles:
  `[BeforeDamage 1, PeekOppTop, Optional 1, OppShuffleDeck]`; the `BeforeDamage` makes the look come before the
  pass-0 "you may").
- Reorder the opponent's top cards: `Search{from: OppTop, look: 5, n: 5, min: 5, dest: Top, rest: Keep}` (first
  pick on top). The chooser knows the new order; the owner's `known_top` is cleared (Fortunate Eye, Disruptive Radar).
- `{"op":"LookPrize"}`: the player picks 1 of the opponent's face-down Prizes it hasn't seen (`PickOpt`, option k =
  the k-th such position) and knows it from then on (Searching Eyes).

**Reveals**
- `Search{from: Hand, dest: "Reveal", n: 99, filter}`: "reveal any number of … from your hand": each picked card is
  shown to the opponent (`known_hand`) and held aside until the search ends (it isn't offered again), then goes
  back to the hand; X = cards revealed. With `distinct_types: true`, X = the number of different types (a second
  card of a revealed type adds nothing, so it isn't offered). `dest: Reveal` needs `from: Hand` (load error).
  Weaponized Swords `[Search{Hand, Reveal, 99, filter {names: [Honedge, Doublade, Aegislash]}}, PerX 60]`;
  Colorful Whip `[Search{Hand, Reveal, 99, filter {kind: Pokemon}, distinct_types}, PerX 30]`. `MAX_HOLD` is 12.
- `{"op":"RevealBottom","n":7,"count":filter,"keep":filter}`: reveal my bottom n cards; X = those matching `count`;
  those matching `keep` are shuffled back into my deck (no shuffle when none is), the others are discarded.
  Bug Out `[RevealBottom{7, count {kind: Pokemon, attack: "Bug Out"}, keep {kind: Pokemon}}, PerX 50]`.

**Other**
- filter field `names: ["Maushold", "Maushold ex"]` (1–4 names): the card name is one of these.
- `Search{dest: Bench, any_stage: true}`: Evolution Pokémon matching the filter may be put onto the Bench too
  (Familial March); only Pokémon. `any_stage` needs `dest: Bench`.
- `UseTrainer{…, costs: true}`: Supporters with modes (each legal mode is its own option, a targeted mode needs a
  target) and with a discard cost (playable when the hand has that many cards; the player picks the cards to
  discard before the effect runs, the whole hand if it is exactly the cost) can be used too (Supernatural
  Shapeshifter). Fix: `UseTrainer{from: MillTop}` now offers the milled card (it read a stale `copy_src`).
  Look-Alike Show (sv5-63) keeps the old behaviour (no `costs`).
- `Attach{from: OppDiscard | OppDeck | OppTop}`: the cards go to the zone owner's Pokémon (the attacker picks them;
  a Pokémon protected from the attack's effects is not a recipient): Mischievous Painting
  `[Attach{from: OppDiscard, n: 3, filter {kind: Energy}}]`.

## Not yet in the language

If a card needs one of these, encode what you can, add an `approx` note, and list the missing op in your report:
- energy-type changes;
- per-Pokémon damage scalers by attached energy type (Armarouge Flame Legion), Trainer coin-flip locks (Quaking
  Fist), "takes N more damage during your next turn" (Pouncing Trap).
