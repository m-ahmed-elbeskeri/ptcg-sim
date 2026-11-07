# Round 5: engine features for the new-card batches (new1–new6)

Sources:
- `data/effects/todo/new/reports/batch1..6.md`, the missing-feature reports from the six encoding agents.
- Every `approx` note in `data/effects/pokemon/new1..6.json`, `data/effects/trainers/new6.json` and
  `data/effects/energy_new1.json`: 274 notes, all read against the printed text in `data/effects/todo/new/batch1..6.json`.
- The 12 attacks / abilities that were left out entirely (Zarude ×2 Overhead Throw, Hop's Sandaconda, Spinarak / Masquerain
  Bug Out, Yanmega ex, Electivire, Manectric, Iono's Voltorb, Miraidon ×2 Photon Cord, Melmetal).
- `data/effects/stronger.json`, whose 4 entries must become exact.
- The reviewer reports `data/effects/review/pokemon_A.md`, `pokemon_B.md` and `trainers_energy.md` (engine-level findings only).
- Requests from the coordinator and from the Python-bindings engineer.
- The current engine, including the Round-4 work in progress in `src/`.

The design follows the conventions of `FEATURES.md` Rounds 1–4:
- The engine never makes a choice that belongs to a player. Every pick is a `Choice` and auto-resolves only through `settle()`.
- Attack effects run in passes (pass 0 = before damage, pass 1 = after, pass 2 = on-damaged triggers).
- Registers: X, Sel.
- Filters are stored out of line (`FRef` / the new `SRef`), so `Effect` stays `Copy` and under about 500 B.
- Every new check is behind a `Pool.feat` flag.
- Hints live in `bots.rs` (`hint_*`), and `heuristic_score` gives a hinted move +100.
- `Game` stays a fixed-size `Copy` struct.

Feature numbers continue from F29: **F30–F57, 28 features** (24 card mechanics, 4 engine-integrity / API).
They are partitioned into a small **interface commit P0** plus **5 parallel work packages P1–P5** (§0.3).

---------------------------------------------------------------------------------------------------

## 0. Summary

### 0.1 Features

"Cards" = card entries (attack or ability owners) whose approx / todo / stronger status the feature removes. Cards that need two
features are listed under both and marked "+F##". Ids are printing ids from `new/batch*.json`; Trainers / Energy go by name.

**Batches 7–12** (741 more cards, `needs-R5` notes in `new7..12.json`, `trainers/new12.json`, `energy_new7.json`) arrived after
the first draft. They are folded in:
- column "b1–6" = cards from batches 1–6, listed in the feature sections;
- column "b7–12" = the additional cards, whose ids and small spec extensions are in **§10**;
- "Total" = the sum.

| # | Feature | Pkg | Effort | b1–6 | b7–12 | Total |
|---|---|---|---|---|---|---|
| F30 | Engine bug fixes: gust in attacks, 64-effect attacks, `Optional` feasibility for "all", multi-trigger abilities | P0 | S | 5 | +3 coin caps* | 8 |
| F31 | Extended filters: Pokémon-in-play state (`SRef`) + new card fields | P1 | M | 25 | 24 | **49** |
| F32 | Count expressions: `Count`, `Cmp`, `CountX`, signed `PerX`, cost / coin / boost / HP scalers, conditional costs | P1 | L | 40 | 47 | **87** |
| F33 | Random cards from the opponent's hand | P4 | S | 10 | 10 | **20** |
| F34 | Own-side and filtered spread / snipe damage (+ per-target coins) | P2 | M | 11 | 8 | **19** |
| F35 | Damage-counter targeting: N distinct targets, `per_x`, "until remaining HP is N" | P2 | M | 7 | 0 | 7 |
| F36 | Damage modifiers: stadium / passive reductions by filter, weakness changes, next-turn boosts, vulnerability (also self), threshold shields, ignore-effects passive, team HP, type change | P2 | L | 20 | 16 | **36** |
| F37 | Retaliation and damage memory: damage taken / dealt, heal by damage dealt, "KO'd by this attack", Tool KO triggers, OnDamaged watchers | P2 | M | 8 | 10 | **18** |
| F38 | Pokémon Checkup modifiers: N-counter Poison / Confusion, extra Checkup counters, OnCheckup trigger, chosen condition, Froslass fixes | P2 | S | 8 | 3 | **11** (+1 fix) |
| F39 | Knock Out / removal effects | P4 | M | 11 | 4 | **15** |
| F40 | Prize and game-end effects | P4 | M | 11 | 1 | **12** |
| F41 | Attached-card effect lists (Energy cards use the Tool vocabulary) | P0 | S | 1 | 0 | 1 (+3 via P2/P3) |
| F42 | Delayed effects and next-turn locks | P3 | L | 19 | 14 | **33** |
| F43 | Event triggers + trigger queue | P3 | L | 14 | 1 | **15** |
| F44 | Retreat modifiers | P3 | M | 12 | 0 | 12 |
| F45 | Heal v2 | P5 | S | 5 | 7 | **12** |
| F46 | Opponent-side actions and Search v3 | P4 | L | 11 | 6 | **17** |
| F47 | Attack legality: first-turn attacks, setup, Tool-granted attacks (+ Ange Floette) | P3 | M | 10 | 1 | **11** |
| F48 | Item cards played as Pokémon (Antique Fossils) | P5 | M | 8 | 0 | 8 |
| F49 | Hidden-information ops | P4 | M | 10 | 8 | **18** |
| F50 | "Before doing damage" Tool discards | P5 | S | 6 | 4 | **10** |
| F51 | Attach / move v3 | P5 | S | 6 | 1 | **7** (+rule fix) |
| F52 | Source-scoped prevention and lock scopes | P5 | S | 6 | 1 | **7** |
| F53 | Coin re-flip (Backtrack Badge) | P2 | S | 1 | 0 | 1 |
| F54 | Trainer legality from public zones | P5 | S | 14 fixes | — | 14 fixes |
| F55 | Loader strictness + build tooling fixes | P0 | S | all | tooling | — |
| F56 | `determinize` correctness | P4 | S | all games | — | — |
| F57 | Bindings API + cheaper `update_info` | P1 / P4 | S | — | — | — |

\* The `CoinCount{until_tails}` / `flips: Count` cards of batch 7 (Hyper Whirlpool, Gormandizer, Work Rush, Ruffians Attack) are
counted under F32. In P0 the 64-effect mask only lifts their 32-effect cap.

### 0.2 Top features by cards unblocked (batches 1–12)

1. F32 Count expressions (87)
2. F31 extended filters (49)
3. F36 damage modifiers (36)
4. F42 delayed effects / locks (33)
5. F33 random hand cards (20)
6. F34 own-side / filtered spread (19)
7. F37 damage memory / heal-by-damage (18)
8. F49 hidden information (18)
9. F46 opponent-side actions (17)
10. F39 KO effects (15)
11. F43 event triggers (15)
12. F54 no-target Trainers (14 fixes)

### 0.3 Work packages (parallel, separate worktrees)

**P0 (interface commit)** lands on `main` *before* the worktrees are cut. One engineer, about half a day. P0 contains:
- F30, F41 and F55;
- the type stubs every package fills in;
- **anchor comments** in each enum / struct / match, one per package (`// ---- R5 P1 ----` … `// ---- R5 P5 ----`). Each
  package inserts only below its own anchors, so the hunks never overlap.

| Pkg | Scope | Features | Cards | Files / functions touched |
|---|---|---|---|---|
| **P1** Counts, conditions, filters | everything that *reads* game state for conditions / scalers / costs | F31, F32, F57 (API part) | **136** | cards.rs: `Count`, `Cond::{Cmp,SelfMatch,OppActiveMatch}`, `XFilter` fields, `CostLess.per`, `CoinCount`, `PerX`, `MillOpp.per_x`. engine.rs: `cond`, `count`, `xmatch` (body only), `attack_pass0` scaler arms, `attack_cost_of` (CostLess), `apply_effect` arms CountX / MillOpp. state.rs: API consts only. bots.rs: `max_x`, `attack_estimate` scaler arms. |
| **P3** Turn structure, triggers, locks | when things may happen and what reacts to them | F42, F43, F44, F47 | **71** | engine.rs: `begin_turn`, `end_of_turn`, `next_turn`, `legal_main` (retreat / attach / evolve / play-lock branches only), `legal_attacks`, `may_attack`, `attack_of`, `retreat`, `retreat_cost_of`, `swap_active` (event emit), `trigger`, new `trig_*`, `step` tail (drain queue), setup (`legal` Setup branch), `heal` (lock check), `play_trainer` (Supporter lock / Quaking Fist). state.rs: Slot `lk_*`, Player locks, `delayed`, Game `trigq`. bots.rs: `score_move` (retreat / attach / attack locks), trigger hints. |
| **P4** Removal, Prizes, hands, zones, hidden info | what leaves play, who takes Prizes, zone ownership, determinize | F33, F39, F40, F46, F49, F56, F57 (update_info) | **83** | engine.rs: `apply_effect` new arms, `process_kos` (prize modifiers, KO destination), `remove_from_play`, `open_pick` / `pick_card` / `close_pick` / `rest_of_look` (Search v3), `run_effects` (`ByOpp`, `Optional.who/else`), `determinize`, `update_info`, `public_cards`. state.rs: Player `prize_up`, `peek_opp`. bots.rs: `hint_choice` for new picks, `evaluate` (prize modifiers). oppmodel.rs: face-up Prizes as evidence. |
| **P2** Damage pipeline, counters, Checkup | every number that becomes damage or damage counters | F34, F35, F36, F37, F38, F53, + reviewer pipeline bugs | **92** (+5 corrected) | engine.rs: `attack_damage`, `deal_attack_damage`, `hit`, `multi_damage`, `main_damage`, `attack_pass1` damage / counter arms, `slot_ok` arms of those ops, `resolve_pend`, `checkup` (counters part), `hp`, `weakness_of`, `bench_shield`, `dmg_shielded`, `counters_ok`, `pmatch` (live `has_ability`). state.rs: Slot `dm_*` fields, Player `poison_n`. bots.rs: `attack_estimate`, `hint_best_target`, `hint_distribute`, `best_attack_damage`. |
| **P5** Attached cards, Trainers, fossils, small ops | card-play legality and attach / heal / tool plumbing | F45, F48, F50, F51, F52, F54 | **44** (+14 fixed) | cards.rs: `CardDef.play_as/twin_of`, Attach / MoveEnergy / DiscardTools / Heal fields. engine.rs: `legal_main` Trainer branch → new `trainer_playable` (one call), PlayBasic branch → `basic_playable` (one call), `apply_effect` arms Heal / HealAll / DiscardTools / Attach, `de_unit` (one_target), `attach_energy` (on_attach hook), `status_immune`, `energy_discarded`, `ability_off` (Bench scope), `fx_blocked` (Item / Supporter kinds). bots.rs: `hint_accel_target`, fossil play score. |

Cards unblocked per package:

| Package | Batches 1–6 | Batches 7–12 | Total |
|---|---|---|---|
| P1 | 65 | 71 | **136** |
| P2 | 55 | 37 | **92** (+5 corrected) |
| P4 | 54 | 29 | **83** |
| P3 | 55 | 16 | **71** |
| P5 | 31 + 14 fixes | 13 | **44** + 14 fixes |

Packages are ordered by cards unblocked over all 12 batches: **P1 → P2 → P4 → P3 → P5**. (The §0.3 table rows keep the first-draft order.) P2 owns every damage-pipeline change, as required.

**Overlaps are small and textual only.**
- `legal_main`: P3 edits retreat / attach / evolve, P5 adds two one-line helper calls in the Trainer and PlayBasic branches.
- `apply_effect`: every package adds new arms below its own anchor.
- `checkup`: P2 edits the counters part, P3 edits only `end_of_turn` (a separate function).
- Cross-package **data** (a card needing features from two packages) is re-encoded in the data pass after all merges (§9).
  No package's *code* depends on another package's code beyond the P0 stubs.

### 0.4 Rounds after merging
1. Merge P0.
2. Run P1–P5 in parallel.
3. Merge in any order. Rebase conflicts are limited to the anchor regions.
4. Run the data pass (§9).
5. Run the rules tests (§7) and `tests/features.rs` (R5 section).
6. Run the heuristic regression (≥ 99.5 % identical games on `tests/heuristic_fixture.txt`; F30's stacking fix changes some games).
   **Re-record the fixture** and state why.
7. Run `ptcg bench --games 40000`. Target: no more than 5 % slower than R4.

---------------------------------------------------------------------------------------------------

## 1. P0: interface commit (merged first)

### F30. Engine bug fixes (S)

**(a) Gust inside an attack does nothing.**
- Cause: `attack_pass1` has no arm for `Gust` / `CoinGust` / `GustAndSwitch`. They fall through to
  `apply_effect(…, target 0)`, and `swap_active(o, 0)` is a no-op. `run_effects` intercepts these ops only for non-attack lists
  (`list != 0`), and attacks never go through `run_effects`.
- Fix: in `attack_pass1`, add
  `Effect::Gust | Effect::CoinGust | Effect::GustAndSwitch => { if CoinGust && !coin → nothing; else return self.open_slot(pool, p, 2, true, er, 0, 0, 0) }`.
  This is the same as `run_effects`. `slot_ok` step 0 already checks `s > 0 && fx(self)`, so Mist Energy / Hide 'n' Sneak
  Benched targets are not legal. `pick_slot` step 0 already swaps.
- Audit of all encodings: script `scratch gust.py` over `pokemon.json` + `pokemon/*.json`. **Affected (attack `Gust`): sv6-127
  Dipplin Syrup Catcher, sv10-110 Arven's Toedscruel Pull, sv10-91 Primeape Drag Off, zsv10pt5-27 Cryogonal Drag Off.**
  - The three "Drag Off" style attacks are `[Gust, DamageAny{amount, where: Active}]` and become exact with the fix: the
    DamageAny pick has one candidate, the new Active, and W/R apply.
  - No `CoinGust` / `GustAndSwitch` occurs inside an attack.
  - `OppEnergyDiscard` in attacks (me4-56 Acid Spray, sv8pt5-20 Whirlpool) was checked: it is correct, because target 0 = the opponent's Active, which is what those texts say.
  - The `Gust` in abilities (me1-73 Hariyama, sv9-136 Hop's Dubwool OnEvolve; sv8-85, sv6-88 Activated) goes through `run_effects`, so it works.
- New op `{"op":"BeforeDamage","n":k}`. At load it sets the `pass0` bits of the next k effects, so any effect can be resolved
  "before doing damage". `attack_pass1` runs them in pass 0 (the existing "non-scaler pass-0 effect" path, which may pause).
  - Gust-then-hit attacks can then be written as `[BeforeDamage 1, Gust]` + base damage. This is equivalent for the three cards
    above, and needed by F50.
- Test: Dipplin vs a 2-Pokémon opponent. The legal moves are a `PickSlot` per Benched Pokémon; after the pick the new
  Active takes 70 with Weakness. A Benched Pokémon with Mist Energy is not offered.

**(b) 32-effect skip mask.**
- `AttackCtx.on: u32` and `AttackDef.pass0: u32` become `u64`.
- `atk_is_on(i)`, `atk_off`: `i >= 64` → a **load error** "attack has more than 64 effects", instead of silently always-on.
- `Effect` count per attack is currently ≤ 40 (Sinistcha ex Re-Brew, which unrolls 10 discards).
- Re-Brew is re-encoded in the data pass with F32 / F35 / F46:
  `[CountX{Discard, filter: Basic Grass Energy}, PlaceCounters{n: 2, per_x: true}, Search{from: Discard, all: true, filter, dest: Deck}]`
  (exact for any number of Energy).
- State: +8 B (`AttackCtx` +4, no Slot change).
- Test: a synthetic attack with 50 effects where effect 45 is guarded by `SkipUnless`.

**(c) `Optional` is auto-declined for "all" amounts.**
- `feasible()` requires `n_energy >= n`, so `Optional, SelfEnergyToHand{n: 99}` is always declined.
- Rule: for `SelfEnergyToHand` / `DiscardSelfEnergy` / `DiscardEnergy` with `n >= 99` or `all`, feasible = "at least 1 matching card".

**(d) `Ability.trigger` becomes a set.**
- `AbilityDef.trigger2: Option<Trigger>`, JSON `"triggers": ["OnEvolve", "OnDamaged"]` (the existing `"trigger"` still works).
- All `ab.trigger == T` comparisons become `ab.has_trigger(T)`: `trigger()`, `resolve_pend`, `legal_main`, `passive_on`.
- Unblocks **mep-16, me2-53 Flygon Sandy Flapping** (data only: `triggers: ["OnEvolve","OnDamaged"]`, `active_only`,
  `ko_only`, `[MillOpp 2]`). The once-per-turn group is shared by both triggers. During the opponent's turn the "once during
  your turn" limit does not apply. That matches the text ("You may also use this Ability if … Knocked Out").

**Interface stubs in P0 (filled in by the packages)**
- `cards.rs`:
  - `SRef(u16)` + `Pool.xfilters: Vec<XFilter>`, with **all** F31 fields declared and parsed (flattened into `CardFilter` JSON).
    `CardFilter.x: SRef` adds 2 B.
  - `enum Count` (F32), fully declared + serde.
  - `Cond::{Cmp, SelfMatch, OppActiveMatch}` variants declared.
  - `fx::{ITEM, SUPPORTER, TOOL, STADIUM, ENERGY}` kind bits.
- `engine.rs`:
  - `Game::pmatch(pool, f: &CardFilter, q, s) -> bool`: card part = `f.matches(card)`, then `xmatch(pool, f.x, Some((q, s)), card)`.
  - `Game::cmatch(pool, f, card) -> bool` for zone cards (`xmatch(…, None, card)`).
  - `Game::pmatch_attacker(pool, f)`: the attacker's slot found by `atk.uid`, else card-only.
  - `xmatch` returns `true` when `x == SRef::NONE`, else `todo!()` until P1 fills it.
  - **P0 also converts every existing filter call site that has a slot in context to `pmatch`**. This is mechanical (grep
    `matches(pool.card(` and `fmatch(`, about 40 sites). After that, P1's new filter fields work everywhere without P1
    touching other packages' functions.
  - `Game::count(pool, p, me_slot, &Count) -> i32`: implements `Const` and `X` only.
  - `Game::fx_kind(pool, er)` (signature + pool): list 0 returns ITEM / SUPPORTER / TOOL / STADIUM / ENERGY from the card's kind.
    Every caller treats "not ATTACK / ABILITY" as before (never blocked) until P5.
  - `fn attached_effects(slot) -> impl Iterator<Item=&Effect>` (F41).
- `state.rs`: no fields. Each package adds its own fields under its anchor in `Slot` / `Player` / `Game`.

### F41. Attached-card effect lists (S, P0)

**JSON:** Special Energy cards get `"effects": [...]` with the Tool vocabulary (`ToolDamage`, `ToolReduce`, `ToolRetreat`,
`ToolHp`, `ToolCost`, `ToolSurvive`, and the new P2 / P3 Tool ops), honouring the card-level `holder` filter.
```json
"Voltaic Lightning Energy": {"provides":["Lightning"], "holder":{"type":"Lightning"}, "effects":[{"op":"ToolDamage","amount":20}]}
```

**Semantics:**
- `tool_effects(slot)` is replaced by `attached_effects(slot)`, which chains the Tool's effects and each attached Energy card's
  `effects`. Each part is filtered by `holder_ok` and the NoTools stadium (for the Tool part only).
- Every consumer (`attack_damage`, `hp`, `retreat_cost_of`, `attack_cost_of`, `bots::tool_mods`) iterates it.
- `Pool.feat.energy_effects` gates the Energy part.

**Unblocks:** Voltaic Lightning Energy (data). Shadowy Darkness Energy needs F36 `ToolShield` (P2); Magnetic Metal Energy needs
F44 `ToolRetreat{set}` (P3).

**Test:** a Lightning Pokémon with Voltaic does +20 to the Active only. A Colorless holder gets +0. Counters are unchanged (§7 T3).

### F55. Loader strictness (S, P0)

- Put `#[serde(deny_unknown_fields)]` on `enum Effect`, `Cond`, `Count` and the raw ability / attack / card structs. Serde
  supports this attribute on internally tagged enums with struct variants; the tag field `op` / `c` / `k` is allowed.
  - If a serde version rejects the combination, use the fallback: `ptcg schema` prints `{op: [fields…]}` (generated by a
    `#[derive]`-free table test that deserializes each variant from a full example and lists the accepted keys), and
    `tools/build_pool.py` rejects unknown keys.
- `build_pool.py --lax` keeps the old behaviour for experiments.
- **Tooling fixes** reported in batches 7–12:
  1. `build_pool.py --only <file>` must also limit the Trainer / Energy inputs (today it still loads every Trainer file, so validating
     a Pokémon batch with an older snapshot fails on newer ops).
  2. `data/effects/energy_new*.json` and `trainers/new*.json` must be merged by the default build. Precedence: the later batch
     number wins per key, with a warning listing every override, e.g. new8 over new2 for dlr-58 / mep-88 / me5-56 / sv9-87, and new10
     over new4 for sv10-3 / mep-82 / me5-28.
  3. Document `rest: "ShuffleBottom"` (it exists in `Rest`; the snapshot binary predates it) and `"Keep"` / `"Top"` (F49) in EFFECTS.md.
  4. Refresh `target/snap` after each round merge.
- P0 must fix any typo the strict build finds in the current data (expected: a handful) and list them in the PR.
- Test: `{"op":"Draw","n":2,"nn":1}` fails to load with the op name and the field in the message.

---------------------------------------------------------------------------------------------------

## 2. P1: counts, conditions, filters (136 cards; 65 from batches 1–6, 71 from 7–12 in §10)

### F31. Extended filters (M)

**JSON:** these new fields can appear in any filter. They are stored in the out-of-line `XFilter` (`CardFilter.x: SRef`).

| Field | Meaning | Context |
|---|---|---|
| `damaged: bool` | has damage counters | in play |
| `counters: n`, `counters_ge: n` | exactly / at least n counters | in play |
| `hp_left_le: n`, `hp_left_ge: n` | remaining HP (`hp(q,s) - damage`) | in play |
| `energy_le: n`, `energy_ge: n` | Energy **cards** attached | in play |
| `has_energy: EType` | an attached Energy provides this type | in play |
| `has_card: filter` | an attached Energy / Tool matches (FRef) | in play |
| `status: ["Poisoned", …]` | the Pokémon (Active) has any of these; `[]` = any Special Condition | in play |
| `retreat: n`, `retreat_le`, `retreat_ge` | current Retreat Cost (`retreat_cost_of`) | in play |
| `evolved_this_turn: bool` | `depth > 1 && entered == turn` | in play |
| `position: "Active" \| "Bench"` | slot position | in play |
| `resistance: EType` | printed Resistance | card |
| `not_owner: "Team Rocket"` | owner prefix is not | card |
| `attack: "Bug Out"` | has an attack with this name | card |
| `name_in_play: "Opp" \| "Me"` | same name as a Pokémon that player has in play | card, game-dependent |
| `type_attached: "Self"` | the Pokémon's type equals a type of Basic Energy attached to the effect's own Pokémon | card, game-dependent |

**Semantics:**
- `xmatch(pool, x, slot: Option<(q,s)>, card)`. Without a slot (zone search), every in-play field fails. Game-dependent card
  fields read the game, and the effect's own Pokémon comes from `Game.fx_self` (set by `run_effects` / `attack_run`).
- New conds:
  - `{"c":"SelfMatch","filter":…}` (the effect's own Pokémon matches);
  - `{"c":"OppActiveMatch","filter":…}`.
- Existing conds `ActiveMatch`, `BenchHas`, `InPlayHas`, `AllInPlay` read slots through P0's `pmatch`, so they accept the new
  fields automatically.
- Existing ops whose filter now reads live state, with no op change (all through P0's conversion):
  - `Snipe.filter`, `DamageAny.filter`, `CountersEach.filter`;
  - `PassiveReduceAll.filter`, `PassiveBenchShield.filter`, `PassivePreventEffectsAll.filter`;
  - `PassiveBoost.filter/vs`, `PassiveImmune.filter` (attacker), `Shield.attacker`, `opp_target_filter`;
  - Gust filters (`GustChoose` gets `filter`), `AttachTo.filter`;
  - Stadium filters, `PassiveAbilityLock.filter`, `PassiveOppCantPlay.filter`.
- `GustChoose{filter?}` and the ability-trigger `Gust{filter?}` gain an optional `filter` (Ledian: `{"hp_left_le":90}`).

**State:** none (the filters are immutable in `Pool`).

**Decisions:** unchanged. A filter only restricts the legal picks, and `settle()` auto-applies a single candidate.

**Bots:**
- `hint_best_target` already ranks by KO; it is restricted to legal slots (`slot_ok`).
- `attack_estimate` evaluates `SkipUnless` with `cond()`, so these work there automatically.

**Tests:**
- Okidogi Chain-Crazed: +130 only while Poisoned (Burned alone: no).
- Raichu Magical Bullet: only damaged Benched Pokémon are offered.
- Ledian: a 100-HP Pokémon with 2 counters (80 left) is offered, a full 100-HP one is not.
- Love Ball finds only names the opponent has in play.
- Fletchling Chirp finds Resistance-Fighting Pokémon.
- Magnezone Upper Spark gets its bonus only on the turn it evolved.
- TR Arbok blocks the opponent's non-TR Pokémon with Abilities.

**Unblocks (25):**
- sv5-138 Drampa (+F32 `Cmp`: all Benched damaged);
- me3-66 Fletchling;
- me2pt5-170 Larry's Staraptor (`status:["Burned","Poisoned"]`);
- mep-90, me5-48 Mega Darkrai ex (Dusk Raid `BenchHas{1,{damaged}}`; Abyss Eye `SkipUnless OppActiveMatch{status:[]}` + existing `KnockOut`);
- sv6pt5-36 Okidogi ex, mep-21 Retaliatory Claw, sv10-113 TR Arbok, zsv10pt5-56 Venoshock, sv6pt5-35 Yveltal Corrosive Winds;
- mep-88, me5-56 Zarude Shadowy Whip (`BenchHas{1,{has_card:{name:"Shadowy Darkness Energy"}}}`; +F34 for Overhead Throw);
- sv6pt5-46 Haxorus, sv6-100 Proud Fangs;
- me2pt5-35 Salazzle, me1-47 Magnezone, dlr-41 Kilowattrel, sv8-131 Gholdengo, sv10-47 Misty's Starmie (`evolved_this_turn`);
- zsv10pt5-11 Amoonguss;
- sv7-3 Ledian, dlr-14 Raichu;
- sv7-65 Alcremie (`type_attached`), sv8pt5-178 Walking Wake ex Catharsis Roar, Love Ball;
- sv5-133 Pidove (`SelfMatch{hp_left_le:30}` + R4 `EvolveFromDeck`).

### F32. Count expressions (L)

**JSON:** a `Count` is an object with tag `k`:

| `k` | Fields | Value |
|---|---|---|
| `Const` | `n` (a bare number is accepted wherever a Count is expected) | n |
| `X` | | X register |
| `Hand` | `side`, `filter?`, `reveal?` | cards in that hand (matching); `reveal: true` reveals the hand (F49) |
| `Deck`, `Prizes`, `PrizesTaken` | `side` | sizes; PrizesTaken = initial Prizes − remaining |
| `Discard` | `side`, `filter?` | cards in that discard pile |
| `Bench` | `side` | Benched Pokémon |
| `InPlay` | `side`, `where?: Any\|Active\|Bench`, `filter?`, `except_self?` | Pokémon (filter may use F31 fields) |
| `EnergyCards` | `side`, `where: Self\|Active\|Bench\|All\|Sel`, `pokemon?`, `card?` | attached Energy cards matching `card` on matching Pokémon |
| `EnergyUnits` | `side`, `where`, `pokemon?`, `etype?` | units provided (`etype` incl. any-type units; Colorless/absent = all) |
| `EnergyTypes` | `side`, `where`, `basic_only?` | distinct types among attached (Basic) Energy |
| `Tools` | `side`, `where` | Pokémon Tools attached |
| `Statuses` | `side`, `where: Active` | Special Conditions affecting it (0–3) |
| `Retreat` | `side`, `where: Self\|Active` | current Retreat Cost (Colorless symbols) |
| `HpLeft`, `Counters` | `side`, `where: Self\|Active` | remaining HP / damage counters |
| `DamageTakenLastTurn` | | damage done to the effect's own Pokémon by attacks during the opponent's last turn (P2 field `dm_taken`) |

`side`: `Me` (default) | `Opp`. `where: Self` = the effect's own Pokémon (attacker / ability holder / Trainer target).

**Ops and fields:**
- `{"op":"CountX","count":{…}}`: X = clamp(count, 0, 255). It is an X-producer, so it resolves in pass 0 before a later `PerX`.
- `PerX{per}`: `per` becomes `i16`. Tinkaton = `damage 240, [CountX{EnergyCards, side Opp, where Active}, PerX{-60}]`, final
  damage ≥ 0 (already clamped in `attack_damage`).
- Cond `{"c":"Cmp","a":Count,"op":"Eq|Ne|Lt|Le|Gt|Ge","b":Count|n}`.
- `CostLess.per`: `"OppPrizesTaken"` (kept) **or** a Count: `{"op":"CostLess","n":1,"per":{"k":"Bench","side":"Opp"}}`.
- `PassiveBoost.per: Count?`: amount × count. The field is parsed in P0; the multiplier is applied in P2's `attack_damage` edit.
- `CoinCount{flips?: n|Count, until_tails?: bool}`: X = heads (Powerful Bolt: `flips: {"k":"EnergyUnits","where":"Self"}`;
  Relentless Burrowing / Wreak Havoc: `until_tails: true`, no cap).
- `MillOpp{n, per_x?}`: n × X cards.
- (P2 adds `per_x` to `PlaceCounters` / `DamageAttacker`; P4 adds Search `all`.)

**Semantics:**
- `count()` is pure and reads the state when evaluated.
- In pass 0, `CountX` runs before the damage, so "for each Energy attached to the opponent's Active" counts before any pass-1 discard.
- `Hand{reveal:true}` calls P4's reveal hook (F49). If P4 is not merged, the count is the same and only the information flag is skipped.
- Costs: `attack_cost_of` evaluates `CostLess.per` on the attacker.
- For "ignore all Colorless in the costs of attacks" (Decidueye ex, Enamorus): `CostLess{n:99}` also removes Colorless added by
  other effects. Do this by applying CostLess after `StadiumCost` / `DefenderCostUp` in `attack_cost_of`.
  - Check the order: printed "ignore all Colorless" means after additions. Current order: base → CostSet → CostLess → +Stadium → +debuff.
  - Move `n >= 99` CostLess to the end.

**State:** none. `Game.x` is already u8.

**Decisions:** none new. Count values are rules, not choices.

**Bots:**
- `bots::max_x` and `attack_estimate` must evaluate `CountX` with `count()`, and use the expectation for `CoinCount`
  (until_tails: 1; flips k: k/2).
- `heuristic_score` gets this through `attack_estimate`.

**Tests (one per Count kind, synthetic SYN5 pool), plus real cards:**
- Tinkaton vs an Active with 3 Energy = 60.
- Sylveon ex with Grass + Grass + Water attached on two Pokémon = 100.
- Ariados String Bind vs Retreat Cost 3 = 100.
- Incineroar ex costs 1 less per opponent Benched Pokémon (and the bots see it as payable).
- Noivern ability only with equal hand sizes.
- Wreak Havoc mills exactly the number of heads before the first tails (seeded RNG).
- Kingambit: +30 × Prizes taken (P2 test).

**Unblocks (40):**
- sv7-123 Talonflame Aero Chase (`Cmp Retreat Opp Active ≥ …`);
- sv5-137 Cinccino (`EnergyCards Self card SpecialEnergy`);
- sv9-128 Noivern, mep-75 / me4-29 Ampharos, rsv10pt5-43 Iron Boulder, sv8pt5-46 Gothitelle (`Cmp Hand Me == Hand Opp`);
- sv8-147 Slaking ex (`Cmp InPlay Opp {ex} ≥ 1`), sv7-92 Swalot, zsv10pt5-59 Krookodile;
- sv10-124 TR Muk Hazardous Venom (`Statuses`), sv7-86 Diancie, sv5-98 Sandy Shocks, sv6pt5-26 Iron Smasher (Slither Wing);
- me2pt5-100 Relentless Burrowing, mep-66 / me3-45 Tyrantrum Wreak Havoc;
- me5-12 Armarouge (`InPlay Bench {has_energy: Fire}`), sv5-34 Incineroar ex, sv7-42 Crabominable;
- rsv10pt5-5 Whimsicott ex (`Hand Opp {kind Trainer} reveal`), me3-12 Decidueye ex;
- mep-94 / me55-2 Alolan Exeggutor (`Require Cmp EnergyUnits Self Grass ≥ 6`, `PassiveHp 250`);
- sv6-23 Sinistcha ex (+F35 +F46), sv6-5 Ariados String Bind;
- me3-29 Dedenne Tail Generator (`CountX` + existing `Attach.per_x`), me2pt5-64 Heliolisk Powerful Bolt;
- sv10-77 / me2pt5-92 Rotom Gadget Show, me2pt5-148 Kingambit (+P2), me1-98 Tinkaton, mep-100 / me55-71 Sylveon ex;
- me5-38 / me5-115 Mega Chandelure ex Phantom Maze, Jett (`CountX InPlay Opp {mega, ex}`, `DrawX`);
- me55-108 Gholdengo Celebration (+F40), sv9-47 Iono's Voltorb (`EnergyUnits All {owner Iono} Lightning`), dlr-48 Enamorus.

### F57a. Bindings API (S, P1: P1 touches state.rs least)
- `pub const N_SLOTS: usize = MAX_SLOTS; pub const BENCH_SIZE: usize = BENCH;` re-exported from `lib.rs`.
- `impl Phase { pub fn index(&self) -> (u8 kind, u8 player) }`.
- `impl Action`:
  - `pub fn trainer_target(&self) -> Option<(side, slot, mode)>`. It decodes `Trainer(h, t)`:
    `t & 31` = target (side<<4 | slot as in PickSlot, or NO_TARGET), `t >> 5` = mode.
  - `pub fn parts(&self) -> (Verb u8, src u16, tgt u16)`: a stable mapping (verb ids fixed in a table with a test that fails if
    a variant is added without an id).
- `Agent: Send`. Every agent in bots.rs is `Send` except the one holding `Rc`. Make `Worlds` hold `Arc` (it already does)
  and add `fn make_send(&self, …) -> Box<dyn Agent + Send>`.
- Test: `parts()` round-trips for every action in 200 random games. `Phase::index` is unique per phase.

---------------------------------------------------------------------------------------------------

## 3. P3: turn structure, triggers, locks (71 cards; 55 + 16)

### F42. Delayed effects and next-turn locks (L)

**JSON:**
```json
{"op":"Delayed","when":"EndOfOppTurn","n":1}, {"op":"DiscardFromPlay","who":"OppActive"}      // TR Grimer, Jynx
{"op":"Delayed","when":"EndOfOppTurn","n":1}, {"op":"KnockOut"}                              // Pinsir Slow Crunch
{"op":"Delayed","when":"EndOfOppTurn","n":1}, {"op":"PlaceCounters","n":9,"where":"Active"}  // Glaceon Permeating Chill
{"op":"Delayed","when":"EndOfThisTurn","n":2,"on":"Player"}, {"op":"SkipUnless","cond":{"c":"Cmp","a":{"k":"Hand"},"op":"Ge","b":5},"n":1}, {"op":"DiscardHandAll"}  // Amarys
{"op":"Delayed","when":"MyNextTurn","n":1}, {"op":"TurnPrizeBonus","n":2,"defending":true}   // Ribombee
{"op":"DefenderLock","attack":true}                         // Freezing Chill, Sheer Cold, Frightening Pattern; Blocking Stomp = SkipUnless OppActiveStage 0 first
{"op":"DefenderLock","smokescreen":true}                    // Sandygast Sand Attack
{"op":"DefenderLock","attach_from_hand":true}               // Glimmora Corrosive Shards
{"op":"AttackLockNext","side":"Me"}                         // Electivire: none of my Pokémon can attack next turn
{"op":"AttackLockNext","side":"Opp","filter":{"energy_le":2}} // Walrein Frigid Fangs
{"op":"SelfNoRetreatNext"}                                  // Slakoth
{"op":"LockThisAttackNext","until_leaves_active":true}      // Gouging Fire ex Blaze Blitz (stronger.json)
{"op":"OppSupporterLock"}                                   // Scream Tail ex Scream
{"op":"OppTrainerCoin"}                                     // Seismitoad Quaking Fist
passive {"op":"PassiveNoHeal","where":"OppActive"}          // Yveltal Life-Locked
```

**Semantics / timing:**
- `Delayed{when, n, on: "Defending"|"Player" (default Defending)}`. The next n effects are **not** run now. A record
  `{er: EffRef(start), n, owner, uid of the Defending Pokémon, turn, when}` is stored. When it fires, `run_effects(owner, card,
  list, start, target)` runs exactly those n effects (a `stop` index in `Resume` limits the run; add `Resume.end: u8`).
  - `EndOfOppTurn`: in `end_of_turn` of the opponent's next turn, before Tool `end_turn` lists.
    - `Defending`: only if the same uid is still the opponent's Active. "Effects of attacks end when it moves to the Bench or
      evolves", so `swap_active` / `evolve_slot` drop records keyed to that uid.
  - `EndOfThisTurn`: at the end of the current turn (Amarys; it is a Trainer, so `on: Player`).
  - `MyNextTurn`: at the start of the owner's next turn (`begin_turn`). Ribombee's `TurnPrizeBonus{defending}` then applies
    only to the KO of that uid ("if the Defending Pokémon is Knocked Out": any KO during that turn, not only by attack damage;
    `TurnPrizeBonus.any_ko: true`).
- When it fires it is still an effect of an attack (`fx_kind` = ATTACK from the stored list). A Pokémon that is protected *then*
  (e.g. Mist Energy attached in the meantime) is not affected. This was chosen as the conservative reading and is documented.
- `DefenderLock{attack?, smokescreen?, attach_from_hand?}` on the opponent's Active (requires `fx_ok`):
  - `Slot.lk_turn = turn + 1`, `Slot.lk_bits |= …`;
  - cleared by `clear_attack_effects`.
  - `attack`: `legal_attacks` empty for it.
  - `smokescreen`: on `do_attack`, flip; tails → the attack does nothing (`af::FAIL`, the attack counts as used).
  - `attach_from_hand`: `Attach` actions and from-hand attaches by effects exclude it.
- `AttackLockNext{side, filter?}`: `Player.atk_lock_turn = turn + (side Me ? 2 : 1)`, `Player.atk_lock_ref = er` (filter read
  live via `pmatch`, so it covers "new Pokémon that come into play").
- `SelfNoRetreatNext`: own Active `no_retreat_turn = turn + 2`.
- `LockThisAttackNext{until_leaves_active}`: `Slot.atk_lock_perm |= 1 << atk`. Cleared by `clear_attack_effects`, so it ends when
  the Pokémon moves to the Bench (and on evolve; Gouging Fire ex is a Basic).
- `OppSupporterLock`: `Player.supporter_lock_turn` (the same mechanism as `item_lock_turn`).
- `OppTrainerCoin`: `Player.trainer_coin_turn`. In `play_trainer` during that turn, the opponent's coin is flipped after the card
  is revealed and before costs. Tails → the card goes to the discard pile with no effect. It still counts as the turn's
  Supporter / Stadium play.
- `PassiveNoHeal{where: OppActive}` (Yveltal): `heal()` checks for a working passive on the opponent's side. The Active only;
  it is not an effect *of an attack*, so attack prevention does not apply. Bots: `heal` arms score 0.

**State:**
- Slot: `lk_turn u16, lk_bits u8, atk_lock_perm u8` (4 B × 18).
- Player: `atk_lock_turn u16, atk_lock_ref EffRef, supporter_lock_turn u16, trainer_coin_turn u16,
  delayed [DelayRec; 3] (9 B each) + n_delayed u8` (≈ 40 B).
- Game: none.

**Decisions:** none new. A delayed list may contain picks; they belong to the owner (Choose(owner) during the opponent's
end of turn, which the engine already supports).

**Bots:**
- `score_move`: attack locks → the locked Pokémon's attacks are illegal (automatic).
- Retreat / attach heuristics skip locked targets.
- `evaluate`: a pending Delayed KO / discard on the opponent's Active is worth that Pokémon's Prize value × 0.8 (it can still retreat).

**Tests:**
- TR Grimer: the Defending Pokémon is discarded at the end of the opponent's turn with its cards. No Prizes. If it retreated first, nothing happens.
- Freezing Chill: no attack is legal for the Defending Pokémon. After a switch, the new Active can attack.
- Frigid Fangs: an opponent's Pokémon with 3 Energy can attack, one with 2 can't, including one that is promoted.
- Electivire: next turn none of my attacks are legal.
- Gouging Fire ex: Blaze Blitz stays illegal for two turns; after retreating and coming back it is legal.
- Seismitoad: tails discards the Trainer and the turn's Supporter is used.
- Amarys: with 5 cards at the end of the turn the hand is discarded; with 4 it is kept.
- Ribombee: the KO of the Defending Pokémon next turn gives +2 Prizes; a different Pokémon gives +0.

**Unblocks (19):** sv8-145 Slakoth, sv10-123 TR Grimer, me55-100 Yveltal, sv8-115 Glimmora, sv8-101 Paldean Tauros,
me55-84 Seismitoad, sv5-38 Gouging Fire ex (stronger.json), sv6-3 Pinsir, dlr-3 Masquerain Frightening Pattern, me5-32 Jynx,
sv6-91 Sandygast, sv6-94 Scream Tail ex, me3-24 Aurorus Freezing Chill, sv8pt5-25 Glaceon, me2pt5-50 N's Vanillish, sv8-45 Walrein,
Amarys, sv7-47 Electivire, sv5-76 Ribombee.
(Jynx / TR Grimer also need P4's `DiscardFromPlay`, Amarys needs P4's `DiscardHandAll`: data pass.)

### F43. Event triggers and the trigger queue (L)

**JSON:** new ability triggers, plus `"watch": filter` and `"event_side"` where needed:

| Trigger | Fires when | Users |
|---|---|---|
| `OppAttachFromHand` | the opponent attaches an Energy card from their hand to one of their Pokémon (Action::Attach or any effect) | Gengar ex Gnawing Curse |
| `OwnAttachFromHand` | I attach an Energy card from my hand (`active_only` holder) | Magearna Auto Heal |
| `OppEvolveFromHand` | the opponent plays a Pokémon from hand to evolve | TR Ampharos Darkest Impulse (`no_stack`) |
| `OppActiveToBench` | during the opponent's turn their Active moves to the Bench (retreat, switch effects) | TR Dugtrio Holes, Magcargo, Mismagius ex (`active_only`) |
| `SelfToBench` | during my turn this Pokémon moves from the Active Spot to the Bench | Clawitzer, Palafin Zero to Hero |
| `AllyMovedUp` | during my turn a Pokémon of mine matching `watch` moves from the Bench to the Active Spot | Latios Lustrous Assist |
| `MilledByOpp` | during the opponent's turn this card is discarded from my deck by their attack / Ability / Item / Supporter | Ferrothorn Startling Drop |

Trigger effect ops, which read the event target (`Game.ev_side, ev_slot`):
- `EventCounters{n}` (counters on that Pokémon; source = this Ability, so `counters_ok(fx::ABILITY)` applies);
- `EventHeal{amount}`;
- `EventStatus{status}` (Mismagius: the *new* Active);
- `EventMoveEnergyToActive{upto: true}` (Latios). Alternatively reuse `MoveEnergy{from: OwnBench, to: OwnActive, upto, n: 99}`;
  prefer the reuse and drop this op if `de_unit` handles it.

Electrified Incisors (Pachirisu attack): `DefenderTrap{counters: 8}` sets `Slot.lk_bits |= TRAP` + `Slot.trap_n` for the opponent's
next turn. The `OppAttachFromHand` hook checks the target slot's trap. It is an effect of an attack done at attack time; the counters
are placed by the delayed effect.

Palafin: `SelfToBench` + `[SwapFromDeck{filter:{"name":"Palafin ex"}}]` (the existing op; target = self). Palafin ex: card field
`"evolve_from_hand": false` (stronger.json). `can_evolve` refuses hand evolution onto Finizen, and Rare Candy / `EvolveFromDeck` refuse it too.

**Semantics / timing:**
- Hook points call `self.emit(ev, side, slot)`:
  - `step` Attach + `attach_energy` from-hand paths (with P5's `attach_from_hand` flag);
  - `evolve_slot` with `from_hand`;
  - `swap_active` (reason: retreat / effect; the current player);
  - `mill` paths (`MillOpp`, `CountX`-milled, opponent effects; source kind from `fx_kind`).
- `emit` scans the *other* / own side for working abilities with that trigger and enqueues
  `TrigRec{card, owner, slot uid, ev_side, ev_uid, ev}` into `Game.trigq [6]`. It never runs them inline: the triggering effect
  finishes first.
- **Drain point**: at the end of `step` (where `end_turn_pending` is honoured), while the phase is `Main` (or `Promote` done),
  and in `resume_pending` after a list completes.
  - Records are resolved FIFO. Ability-owner order: the player whose turn it is first, then the other (rules: the turn player's effects first).
  - Re-check `ability_off`, `requires_ok`, the uid still in play, and the event target still in play.
  - Optional ("you may") → `RunYesNo` for the owner. Mandatory → `run_effects(owner, card, 1, 0, holder slot)`.
- `no_stack` (P2's flag) abilities enqueue at most one record per event.
- "Once during your turn … you may use this Ability" (Clawitzer, Latios) uses the ability's own once-per-turn (`ability_turn`).
- Ferrothorn: `MillOpp`, `CopyAttack{MillTop}`-style opponent mills and discard-from-top effects call `emit(MilledByOpp)` per
  milled card id. The ability is read from the *card* (it is in the discard pile now, so `ability_off` does not apply; still check
  passive-lock stadiums, which apply to Pokémon in play only, so none apply).

**State:** Game `trigq [TrigRec; 6]` (6 B each) + `n_trig`, `ev_side, ev_slot` (≈ 40 B). Slot `trap_n u8`.

**Decisions:** optional triggers → `RunYesNo` of the owner. Picks inside run as normal choices of the owner.

**Bots:**
- `hint_choice` for `RunYesNo` of a trigger: yes (all current triggers are beneficial to their owner).
- `score_move`:
  - an Attach that will trigger the opponent's Gnawing Curse / Electrified Incisors costs counters × value;
  - an evolve under TR Ampharos costs 40 HP;
  - a retreat under Holes costs 20.
- Implement it as `bots::trigger_penalty(pool, g, a)` (one function, used by `score_move`).

**Tests:**
- Gengar ex: the opponent's manual attach + an ability attach (AttachFromHand) each give 2 counters. Under Hide 'n' Sneak
  (ability-effect prevention) none.
- Ampharos ×2 → 4 counters, not 8 (no_stack).
- Mismagius: the opponent's switch confuses the new Active. During my own turn nothing happens.
- Ferrothorn milled by the opponent's `MillOpp` → they mill 8. Milled by my own Dragon Pulse → nothing.
- Clawitzer: after retreating, the Yes/No is offered once per turn.
- Palafin: retreating with Palafin ex in deck → the player may swap. Palafin ex can't evolve from hand.
- A queue overflow is impossible with 6 records (debug_assert).

**Unblocks (14):** sv5-104 Gengar ex, me1-101 Latios, me2pt5-101 TR Dugtrio, sv5-29 Magcargo, sv10-74 TR Ampharos,
me4-63 Ferrothorn, sv9-107 Magearna, me2-36 Mismagius ex, me1-38 Clawitzer, sv6-60 Palafin, sv8pt5-151 Palafin ex
(stronger.json), me1-51 Pachirisu. Flygon ×2 are handled by P0 (d).

### F44. Retreat modifiers (M)

**JSON:**
```json
passive {"op":"PassiveRetreat","set":0,"side":"Me","filter":{"energy_le":0},"self_only":true}   // Charmander, Ethan's Magcargo
passive {"op":"PassiveRetreat","set":0,"filter":{"has_energy":"Metal"}}                         // Archaludon Metal Bridge
passive {"op":"PassiveRetreat","set":0,"self_only":true} + Require Cmp InPlay Opp {ex} ≥ 1      // Wimpod Punk Out
passive {"op":"PassiveRetreat","delta":-2,"where":"Active","bench_only":true}                   // Toedscruel (while on the Bench)
passive {"op":"PassiveRetreat","delta":1,"side":"Opp","where":"Active","filter":{"evolution":true}}  // Ariados Big Net
passive {"op":"PassiveRetreat","delta":1,"side":"Opp","where":"Active"}                         // Mega Chandelure Binding Flame
passive {"op":"PassiveRetreatCoin"}                                                             // Goodra Slimy Sliding (no_stack)
energy  "effects":[{"op":"ToolRetreat","set":0}]  + "holder":{"type":"Metal"}                   // Magnetic Metal Energy
tool    [{"op":"ToolRetreat","n":1},{"op":"ToolRetreat","set":0,"cond":{"c":"SelfMatch","filter":{"hp_left_le":30}}}]  // Rescue Board
```

**Semantics:**
- `retreat_cost_of(q, s)` order: printed → Stadium `set` → `+delta` effects (Gravity Gemstone, debuff, PassiveRetreat delta > 0)
  → reductions (Tool n, PassiveRetreat delta < 0) → `set: 0` effects last ("has no Retreat Cost" wins over additions; ruling).
  `bench_only`: the passive holder must be on the Bench.
- `ToolRetreat{set, cond}` gains `set` and `cond` (cond evaluated with self = the holder). Applies to Energy effects through F41.
- `PassiveRetreatCoin`: in `retreat()`, before paying, if the opponent has a working copy: flip the retreating player's coin.
  Tails → nothing is discarded, no switch, and `retreated = true` (the retreat for the turn is used). One flip regardless of copies.
- `PassiveNoRetreatBasic` stays (sugar).

**State:** none. **Decisions:** retreat payment unchanged (cost 0 → no pick).

**Bots:**
- Retreat scoring uses `retreat_cost_of` already.
- Slimy Sliding: the expected retreat value × 0.5.

**Tests:**
- Charmander has cost 0 only with no Energy attached.
- Archaludon makes any Metal-Energy holder free.
- Toedscruel on the Bench: Active cost −2, and nothing while it is Active.
- Ariados +1 only for Evolution Actives.
- Rescue Board: 0 at ≤ 30 HP left.
- Goodra tails: Energy kept, no switch, and retreat is not legal again that turn.

**Unblocks (12):** mep-77 / me4-68 Goodra, sv9-89 Toedscruel, me2-11 Charmander, me2pt5-24 Ethan's Magcargo, sv6-5 Ariados
(ability), dlr-10 Wimpod, sv8pt5-70 Archaludon, me5-38 / me5-115 Mega Chandelure ex (ability), Magnetic Metal Energy, Rescue Board.

### F47. Attack legality: first turn, setup, Tool attacks (M)

**JSON:**
- Attack field `"first_turn": true`: "If you go first, you can use this attack during your first turn".
- Passive `PassiveFirstTurnAttack` (Meloetta ex: "If you go first, this Pokémon can attack during your first turn").
- Card field (Pokémon) `"setup_active_any_stage": true` (Cinderace Explosiveness).
- Tool `"attacks": [...]` with `"user": filter` (Core Memory `{"name":"Mega Zygarde ex"}`, Mega Rayquaza Cap). Attack cost and
  damage are imported from the printed Tool text by build_pool.

**Semantics:**
- `may_attack`: the first-turn ban is lifted for an attack with `first_turn` or under a working `PassiveFirstTurnAttack`.
- Setup: `legal` in `Setup(p)` also offers `SetupActive(h)` for that card. It enters face down (no rule change in this engine:
  setup is hidden until `SetupDone` already). It is a Stage 2 in play with `depth = 1`: it can't be Rare Candy'd onto and is treated
  as its own stage (it is the printed card). Mulligan logic: it counts as a Basic for "has a Basic in hand" **only** for the Active
  choice. Rules: you still need a Basic to avoid a mulligan. Confirm: the card says "you may put it face down in the Active Spot";
  the Cinderace ruling says you still need a Basic for setup, so do not change mulligan.
- Tool attacks: `attack_of(code)` gains `ATK_TOOL = 0x40 | j` (the Active's Tool, attack j). This uses R4's code-space pattern
  (`ATK_BENCH`). `legal_attacks` lists them when the user filter matches and the cost is payable (`attack_missing_of`).
  The attack's damage type = the attacker's type.

**State:** none.

**Bots:** `attack_estimate` already takes (card, i). Tool attacks are normal attacks.

**Tests:**
- Volbeat Quick Sign is legal on turn 1 for the first player, and other attacks are not.
- Meloetta ex can attack on turn 1.
- Core Memory on Mega Zygarde ex lists Geobuster (350), and on another Pokémon it doesn't.
- Cinderace can be the setup Active with a Basic on the Bench, and with no Basic in hand it is still a mulligan.

**Unblocks (9):** me1-105 Delibird, sv6-9 Volbeat, dlr-33 Raikou ex, me2pt5-67 Tapu Koko, zsv10pt5-44 Meloetta ex,
me1-28 Cinderace, sv8-1 Exeggcute (+R4 data), Core Memory, Mega Rayquaza Cap.
Ange Floette ("can be put into play during the same turn as Prism Tower"): the Stadium-play check in `legal_main` allows a second
Stadium when it is Ange Floette and the first was Prism Tower (card field `"stadium_after": "Prism Tower"`). Also P3. **Total 10**
(counted in the P3 sum with Ange Floette).

---------------------------------------------------------------------------------------------------

## 4. P4: removal, Prizes, hands, zones, hidden info (83 cards; 54 + 29)

### F33. Random cards from the opponent's hand (S)

**JSON:** `{"op":"OppHandRandom","n":1,"dest":"Discard|Deck|Bottom","reveal":true}`

**Semantics:**
- Uniform random among the opponent's hand cards (`self.rng`). This is not a choice: "choose a random card" is randomness.
- `Deck` shuffles. X = cards moved. `reveal` marks the card public (F29 `seen`).
- Inside attacks it is a pass-1 effect. Effect prevention does not apply: hands are not Pokémon.

**State / decisions:** none.

**Bots:** `attack_estimate` + 10 per card. `determinize` already re-deals the hidden hand, so the bot's sampled "random" card is
consistent with its beliefs.

**Tests:**
- Furfrou: the hand goes from 5 to 4 cards, the discard pile grows by 1, and the card is uniform over 10k seeds (χ²).
- TR Meowth: the card goes back into the opponent's deck and the deck is shuffled (the opponent's `known_top` is cleared).

**Unblocks (10):** sv6-138 Ambipom, me3-67 Furfrou, me2pt5-161 TR Meowth, sv8pt5-64 Tyranitar ex, me2pt5-135 Mega Scrafty ex,
me2pt5-139 Mandibuzz ex, sv10-77 Rotom Astonish, sv8pt5-34 Espeon ex Psych Out, sv10-85 TR Chingling, sv6-51 Snorunt.

### F39. Knock Out / removal effects (M)

**JSON:**
```json
{"op":"KnockOut","where":"Choose","side":"Opp","filter":{"stage":0},"bench_only":true}       // Alolan Exeggutor ex tails
{"op":"KnockOut","where":"Choose","side":"Opp","filter":{"counters":6}}                      // Glaceon ex Euclase
{"op":"KnockOut","where":"Each","side":"Opp","filter":{"hp_left_le":50}}                     // Yveltal ex Soul Destroyer
{"op":"KnockOut","where":"LeastHp","side":"Both","except_self":true}                         // Inteleon Bring Down
{"op":"KnockOut","where":"Attacker"}                                                         // Gengar ex Fainting Spell (OnDamaged ko_only, after Flip)
{"op":"DiscardFromPlay","who":"OppActive|Self"}                                              // TR Moltres ex, Revavroom ex
{"op":"SelfToDeck","top":true,"discard_attached":true}                                       // Misty's Psyduck
{"op":"SelfToHand","discard_attached":true}                                                  // TR Crobat ex Assassin's Return
passive {"op":"PassiveKoTo","dest":"Hand","by_attack":true}                                  // Gengar Infinite Shadow
```

**Semantics:**
- A KO by an effect is **not damage**: no survive effects, no on-damaged triggers.
- It **is an effect**: `fx_ok(kind, p, side, s)` per target. A protected Pokémon is not a legal `Choose` pick, and is skipped for `Each`, `LeastHp` and `Attacker`.
- Damage-only protection (Tera Bench, Shaymin, `PassiveImmune`, damage-only `Shield`) does not stop it (§7 T12).
- `LeastHp`:
  - candidates are the unprotected Pokémon (both sides, except the attacker) with minimal remaining HP;
  - a tie → `PickSlot` among them (sides 3). A single one auto-resolves.
- KO'd Pokémon go through `process_kos(by_attack = false)`: Prizes as usual. Attacker-KO Prizes go to the defender's owner.
- `DiscardFromPlay`:
  - `remove_from_play` to the discard pile with no KO, so no Prizes;
  - a removed Active → `need_active` promotion (and a win check if no Pokémon is left);
  - it is an effect (fx check for OppActive).
- `PassiveKoTo{dest: Hand}`: in `process_kos`, when this Pokémon is KO'd by attack damage (`by_attack`), its evolution stack goes
  to the hand and attached cards to the discard pile. Prizes are still taken.
- `SelfToDeck{top}`: the stack goes on top of the deck in this order: the top card first, so the Pokémon card is on top (`known_top += depth`).

**State:** none. **Decisions:** `Choose` / tie → `PickSlot` (attacker).

**Bots:**
- `attack_estimate`: `KnockOut` = the target's remaining HP + Prize value.
- `hint_best_target` reused (the KO value = Prizes).

**Tests:**
- Euclase offers only Pokémon with exactly 6 counters and not a Mist Energy holder (§7 T12).
- Soul Destroyer KOs all ≤ 50 at once and the Prizes are summed.
- Bring Down with a tie asks the attacker; with my own Pokémon least, it KOs mine (the opponent takes Prizes).
- Fainting Spell: heads KOs the attacker, and it works even though Gengar was KO'd.
- Infinite Shadow: Gengar goes to hand and the opponent takes 2 Prizes.

**Unblocks (11):** me3-50 Gengar, me55-90 Gengar ex, sv10-122 TR Crobat ex (Assassin's Return; Biting Spree in F35), me3-53 Yveltal ex,
sv8-133 Alolan Exeggutor ex, sv10-31 TR Moltres ex, sv6pt5-15 Revavroom ex, mep-2 / me1-41 Inteleon, sv8pt5-26 Glaceon ex, sv10-45 Misty's Psyduck.

### F40. Prize and game-end effects (M)

**JSON:**
```json
passive {"op":"PassivePrize","delta":-1,"ko":{"type":"Darkness"},"by":{"ex":true},"by_attack":true}   // Mega Gengar ex (no_stack)
passive {"op":"PassivePrize","delta":-1,"self_only":true,"by_attack":true} + Require InPlayHas Pecharunt ex  // Munkidori ex
passive {"op":"PassivePrize","set":0,"self_only":true,"by":{"ex":true},"by_attack":true}               // Shedinja
passive {"op":"PassivePrize","delta":1,"side":"Opp","ko":{"stage":0},"by_self":true,"by_attack":true}  // Hydreigon ex
passive {"op":"PassivePrize","delta":1,"side":"Opp","where":"Active","coin":true}                       // Togekiss (no_stack)
{"op":"TakePrizes","n":1}                     // Umbreon ex Onyx; Gholdengo: Require Cmp Hand == 30, TakePrizes 2, ShuffleHandIntoDeck
{"op":"TakePrizes","n":1,"both":true}         // Lt. Surge's Bargain (yes branch; F46 Optional{who: Opp, else})
{"op":"WinGame"}                              // N's Sigilyph: Require MyPrizesEq 1
```

**Semantics:**
- `process_kos`: for each KO'd Pokémon, `prizes = printed (+ex/mega)` → Tool / Energy `prize_reduce` → `PassivePrize` of the KO'd
  Pokémon's owner (side Me: reductions; `set` wins) → the taker's `PassivePrize` (side Opp: additions; `coin` flips the taker's coin)
  → `TurnPrizeBonus` / `ExtraPrizeIfKo`. Floor at 0.
  - `by`: the attacker filter (the attacking card from `atk.attacker`, KO by attack damage only when `by_attack`).
  - `ko`: the KO'd Pokémon's filter.
  - `by_self`: the attacker is this Pokémon.
- `no_stack` (P2's flag): one application per modifier name.
- `TakePrizes{n, both}`: Prizes are taken like KO Prizes (face down, random from the remaining).
  - With `both` the current player takes first.
  - Win check: after taking, a player with 0 Prizes wins. Both at 0 → `DRAW` (standard rule: sudden death, modelled as a draw).
- `WinGame`: the current player wins at once.

**State:** none.

**Bots:** `evaluate` already reads Prizes. `hint_choice` for Lt. Surge's (the opponent): yes iff the opponent is ≤ the player in Prizes.

**Tests:**
- Mega Gengar ×2: a Darkness Pokémon KO'd by an ex gives 1 fewer (not 2); by a non-ex, normal.
- Shedinja KO'd by an ex: 0 Prizes; by a non-ex: 1.
- Hydreigon: +1 only vs Basics and only for its own attacks.
- Onyx takes 1 Prize; the last Prize wins.
- Sigilyph wins only with exactly 1 Prize left.

**Unblocks (11):** sv8pt5-60 Umbreon ex, mep-73 / me2pt5-125 / me2-56 Mega Gengar ex, sv6pt5-37 Munkidori ex,
rsv10pt5-67 Hydreigon ex, me55-108 Gholdengo (+F32), sv9-64 N's Sigilyph, me1-61 Shedinja, me2pt5-82 Togekiss, Lt. Surge's Bargain (+F46).

### F46. Opponent-side actions and Search v3 (L)

**JSON:**
```json
{"op":"ByOpp","n":2}, {"op":"HandToBottom"}, {"op":"DrawX","per":1}                                          // Meddling Memo
{"op":"ByOpp","n":1}, {"op":"Attach","from":"Hand","n":3,"upto":true,"filter":{"kind":"BasicEnergy"}}, {"op":"Attach","from":"Hand","n":3,"upto":true,"filter":{"kind":"BasicEnergy"}}  // Delibird Pleasing Present (opponent first, then me)
{"op":"Optional","who":"Opp","n":1,"else":1}, {"op":"TakePrizes","n":1,"both":true}, {"op":"Draw","n":4}     // Lt. Surge's Bargain
{"op":"Search","from":"OppTop","look":5,"n":5,"filter":{"kind":"Pokemon","stage":0},"dest":"Bench","rest":"Shuffle"}  // Sableye Lure Out, Accompanying Flute
{"op":"Attach","from":"OppDiscard","n":3,"upto":true,"filter":{"kind":"Energy"}}                             // Grafaiai (recipients: the zone owner's Pokémon)
{"op":"Search","from":"Bottom","look":7,"all":true,"filter":{"kind":"Pokemon","attack":"Bug Out"},"dest":"Deck","rest":"Discard"}, {"op":"PerX","per":50}  // Bug Out ×4
{"op":"Search","from":"Discard","all":true,"filter":{"kind":"BasicEnergy","type":"Grass"},"dest":"Deck"}      // Re-Brew tail
{"op":"UseTrainer","from":"OppHand","filter":{"kind":"Supporter"},"optional":true}                           // Mr. Mime Look-Alike Show
{"op":"UseTrainer","from":"MillTop","filter":{"kind":"Supporter"}}                                           // Ninetales Supernatural Shapeshifter
```

**Semantics:**
- `ByOpp{n}`: the next n effects run with `p = opponent` (their zones, their choices, `Choose(opponent)`).
  - Implemented in `run_effects` / `attack_pass1` by pushing a `Resume` with `player = opp` and `end = i + 1 + n`, then continuing the outer list as `p`.
  - Effect-prevention source stays the original card (kind from the EffRef).
- `Optional{who: "Opp", else: m}`:
  - the YesNo belongs to the opponent;
  - Yes → run n, skip m;
  - No → skip n, run m.
  - `else` also works without `who`.
- Search / Attach `from: OppTop | OppDeck | OppDiscard | OppHand` (normalised to `who = opponent` like R1's `OppHand`).
  - Destinations belong to the zone owner (`Bench` = their Bench, `Attach` recipients = their Pokémon), the R1 rule.
  - The choosing player is the effect's player.
- Search `all: true`: every matching card in the looked-at region is taken with no choice. X = cards taken.
- **Bug fix:** `from: Bottom` now honours `rest` (Masquerain). `rest_of_look` treats the Bottom window like Top.
- `UseTrainer{from, filter, optional}`: candidates → `PickOpt` (or auto). The Supporter's effect list (list 0) runs as this
  attack's effect with `target = NO_TARGET`.
  - `run_effects` with list 0 and NO_TARGET opens a `PickSlot` for a targeted op (Gust → opponent's Bench, Switch → own Bench,
    Heal → own damaged), using `Target` → sides mapping from `trainer_targets`.
  - Its `Require`s must hold, else it is not a candidate.
  - The card itself stays where it is (the opponent's hand / my discard pile). "Use the effect" does not count as playing a Supporter.

**State:** `Resume.end: u8` (shared with F42; whoever lands second rebases). Nothing else.

**Decisions:**
- All are the deciding player's own choices.
- `ByOpp` makes the opponent decide, e.g. how many Energy to attach. The engine never decides for them.

**Bots:**
- `hint_choice` for an opponent-owned Attach: the usual `hint_accel_target`.
- For Lure Out: take every Basic with HP ≤ 70 (bench clutter for spread).
- `UseTrainer`: the hint is the highest `hint_search_score` Supporter.

**Tests:**
- Meddling Memo: the opponent with 6 cards ends with 6 new cards and their old hand at the bottom.
- Delibird: the opponent chooses first (Choose(opponent)), then I do.
- Lure Out puts the picked Basics onto *their* Bench (respecting their Bench size) and shuffles the rest.
- Bug Out with 3 matching cards in the bottom 7 does 150, those 3 are shuffled in, and the other 4 are discarded.
- Mr. Mime using the opponent's Boss's Orders: I pick their Benched Pokémon.
- Ninetales milling an Item does nothing.

**Unblocks (11):** dlr-60 Sableye, sv8-121 Grafaiai, me1-20 Ninetales, sv5-63 Mr. Mime, me4-18 Delibird, Accompanying Flute,
Meddling Memo, dlr-58 Spinarak, dlr-3 Masquerain Bug Out, me5-9 / dlr-6 Bug Out (Combee / Sizzlipede).

### F49. Hidden-information ops (M)

**JSON:**
- `{"op":"RevealOppHand"}` (Espurr See Through, Silent Wing): the whole hand becomes `known_hand` for me (F29).
- `{"op":"PeekOppTop","look":5,"reorder":true}` (Gothorita, TR Dottler): I pick the order (sequential `Pick` from the window, the
  first pick goes deepest). `Player.peek_opp = 5`: I know the opponent's top 5.
- `{"op":"PrizeFaceUp","optional":true}` (Cresselia Crescent Purge: `[PrizeFaceUp{optional}, SkipUnless XGe 1, BonusDamage 80]`).
- `{"op":"LookPrize"}` (TR Blipbug): information only, `prize_seen` for me.
- `{"op":"PrizeHandSwap"}` (TR Bother-Bot):
  1. turn a face-down opponent Prize face up (random among the face-down ones);
  2. reveal a random card of their hand;
  3. YesNo for me: swap them.
- `{"op":"HandTopSwap"}` (Gumshoos Evidence Gathering): pick a hand card. It goes on top of the deck and the previous top card goes
  into my hand. The swap is simultaneous, so the old top card is unseen when picking.
- `Search{from: Top, look: 1, rest: "Keep"}` (Morpeko Snack Seek: "you may discard that card"; `Rest::Keep` = not taken cards stay on
  top in order, known to me).
- `reveal: "all"` on a Search (Weaponized Swords: the revealed set is all picks; information only, already exact).

**Semantics:** `Player.prize_up: u8` (bit k = Prize k is face up), `peek_opp: u8`, `prize_seen: u8`.
- `determinize` keeps face-up Prizes and the observer's seen Prize fixed.
- It keeps the opponent's top `peek_opp` cards fixed when the observer peeked.
- `deck_changed` clears `peek_opp` on shuffles.
- The oppmodel adds face-up Prizes to the evidence K (`public_cards`).

**State:** Player +3 B. **Decisions:** reorder = sequential Picks (`hint`: worst-for-opponent order = lowest `hint_search_score` on top).

**Bots:** information only. `Worlds` uses it automatically through `determinize`.

**Tests:**
- After Fortunate Eye, 500 determinizations all keep the chosen top 5.
- A face-up Prize is never re-dealt.
- Gumshoos: the hand size is unchanged and the old top card is in hand.

**Unblocks (10):** sv5-126, sv10-15 TR Blipbug, sv6pt5-21 Cresselia, sv8-84 Espurr, rsv10pt5-42 Gothorita, sv10-88 TR Dottler,
TR Bother-Bot, me1-110 Gumshoos, sv6-72 Morpeko, mep-67 (information exactness).
Milotic sv6-50 Mentally Calm (P4, because it touches `remove_from_play`): passive `PassiveNoReturnToHand{side: Opp}`.
`remove_from_play(to_hand)` and `ToHand` / `SelfToHand` / `Scoop`-type effects on the opponent's Pokémon and attached cards are not
legal / do nothing while it works. **(+1 → P4 total 54 for batches 1–6.)**

### F56. determinize correctness (S, P4)

1. **Known hand.**
   - `determinize` (the oracle path, also the fallback of `determinize_with`) shuffles the opponent's whole hand into the unseen pool.
   - Fix: keep `p[1-obs].known_hand` cards in the hand (remove them from the pool multiset first) and re-deal only
     `hand.len() - known_hand.len()` slots.
   - With `track_info = false`, `known_hand` is empty, so behaviour is unchanged.
2. **Opponent-deck choices.**
   - When `obs` is choosing (`Phase::Choose(obs)`) and `choice.who != obs` with `zone ∈ {Deck, Top, Bottom}` (Lure Out,
     Accompanying Flute, `PeekOppTop`, opponent `CopyAttack{OppTop}`), keep the opponent's deck order.
   - Shuffle only the opponent's hidden hand ∪ Prizes (or keep the looked-at window and shuffle the rest of the deck with hand / Prizes).
   - Mirror: when obs searches its own deck, its deck stays (the existing rule).
3. Extend the leak test (`tests/features.rs` F29 leak test):
   - (a) after `RevealOppHand`, every determinization contains the known cards;
   - (b) during a Lure Out pick, the window cards are identical in every determinization;
   - (c) `card_count` is invariant.

### F57b. Cheaper `update_info` (S, P4)

`track_info` costs about 30 % of single-thread step time: `update_info` rescans all zones every step.
- Make it incremental. `Game.info_dirty: u8` (bit per player) is set by the few mutators that change public multisets or hands:
  `reveal_in_hand`, discard pushes, `put_in_play`, `attach_energy`, `remove_from_play`, `pick_card(reveal)`, `hand_to_deck`, the
  new P4 ops.
- `update_info` returns at once when clean.
- The known_hand ⊆ hand check runs only for a dirty player.
- The `seen` update keeps a running public multiset count only for card ids touched (pass the id to `mark_public(q, c)`), not a full rescan.
- Acceptance:
  - `bench` with `--track-info` ≤ 10 % slower than without;
  - byte-identical `seen` / `known_hand` to the old implementation over 2,000 random games (test).

---------------------------------------------------------------------------------------------------

## 5. P2: damage pipeline, counters, Checkup (92 cards; 55 + 37; + 5 corrected)

All changes go through `attack_damage` / `deal_attack_damage` (`hit`), the single pipeline of §3.0 R3.

### P2-bugs (reviewer + user)

1. **PassiveBoost stacking** (user bug b; reviewer A3, B).
   - `AbilityDef.no_stack: bool`, JSON `"no_stack": true`. `build_pool.py` sets it automatically when the ability text contains
     "doesn't stack" (14 standard cards).
   - The `seen` name-dedup in `attack_damage` applies only to `no_stack` abilities.
   - The same flag is honoured by `PassiveReduceAll`, `PassiveHpAll`, `PassivePrize`, `PassiveRetreatCoin`, the F43 triggers and
     `PassiveEnergyBoost` (Wild Growth already "first working one").
   - **Behaviour changes (weaker → exact):**
     - now stacking: me1-84 Garganacl, sv8-21 Victini, sv8pt5-158 Iron Crown ex, sv10-8 Cynthia's Roserade, sv9-7 Lilligant,
       sv6pt5-2 Galvantula, me2-62 Seviper, sv10-92 Annihilape, sv7-38 Carracosta, zsv10pt5-3 Serperior ex
       (self-only ones are unaffected), and sv8pt5-67 Bronzong (PassiveReduceAll, no clause);
     - still no-stack: sv9-117 Hop's Snorlax, sv7-119 Bouffalant, sv10-86 Steven's Carbink, me3-24 Aurorus, Meganium ×2, sv9-37 Ludicolo.
   - Test: 2 Garganacl +60; 2 Hop's Snorlax +30.
2. **Live `has_ability`** (reviewer A4).
   - In `pmatch` / `pmatch_attacker`, a filter `has_ability: true` matches only if the Pokémon's Ability is not switched off
     (`!ability_off(q, s)`); `has_ability: false` matches a Pokémon whose Ability is off.
   - Fixes sv6-112 Cornerstone Mask Ogerpon ex (PassiveImmune) and sv6pt5-2 Galvantula (`vs`) under Iron Thorns ex / ability-lock Stadiums.
   - Test: Iron Thorns ex (Initialization: Rule Box Pokémon have no Abilities) attacks Ogerpon ex, and the damage goes through.
3. **Froslass Freezing Shroud** (reviewer A1, A2) → F38.

### F34. Own-side and filtered spread / snipe damage (M)

**JSON:**
```json
{"op":"SpreadBench","amount":30,"side":"Own"}                                  // Diggersby, Centiskorch drawback, Sandaconda
{"op":"Snipe","amount":30,"side":"Own"}                                        // Zarude Overhead Throw, Manectric, Girafarig Dual Headbutt
{"op":"DamageEach","amount":100,"side":"Opp","where":"Any","filter":{"ex":true},"ignore_wr":true}   // Flygon ex Sonic Peridot (base 0)
{"op":"DamageEach","amount":50,"side":"Opp","where":"Bench","filter":{"ex":true}}                   // Mewtwo ex Photon Bullets (+ main hit), Vaporeon ex Severe Squall
{"op":"DamageEach","amount":50,"side":"Both","where":"Any","filter":{"damaged":true},"except_self":true}  // Collateral Bolts
```

**Semantics:**
- `SpreadBench.side: Opp (default) | Own | Both` (`both: true` = Both, kept). `Snipe.side: Opp | Own`.
- `DamageEach`: one `hit` per matching Pokémon. The filter is evaluated **before** any of the hits, so the set is fixed.
- W/R only on the opponent's Active, unless `ignore_wr`. The attacker's "+N" only applies to the opponent's Active (existing rule).
- **Damage to my own Pokémon from my own attack:**
  - no W/R, no attacker boosts;
  - the defender's reductions / prevention that say "from attacks from your opponent's Pokémon" do not apply. Implemented: `attack_damage`
    with `q == p` skips steps 2–5 except the Tera Bench rule, which applies to any attack ("prevent all damage done to this Pokémon by attacks").
  - Prevention effects that are not "opponent's" (e.g. Neutralization Zone "attacks from the opponent's Pokémon ex": opponent → skip) follow their text field `from_opp` (default true).
  - Survive effects apply to own damage too (they say "damage from an attack from your opponent's Pokémon" for most: `PassiveSurvive.from_opp`
    default true → skipped).
- `Snipe{side: Own}` with an empty Bench → nothing (no pick). With a Bench it is the attacker's `PickSlot` over its own Bench (sides 1).

**State:** none. **Decisions:** `Snipe{Own}` pick (attacker).

**Bots:**
- `attack_estimate` subtracts own-Bench damage × the value of each own Benched Pokémon, plus the KO risk of own Pokémon (−Prize value when it KOs one).
- `hint_best_target` for own snipe: the Benched Pokémon with the most remaining HP and no Ability value (lowest `hint_search_score`).

**Tests:**
- Centiskorch: the opponent's Bench is not hit and mine is hit for 30.
- Own-Bench damage ignores my Bouffalant Curly Wall (opponent-only), but a Tera on my Bench takes none.
- Sonic Peridot hits every ex once, without Weakness.
- Collateral Bolts hits damaged Pokémon on both sides except itself, and a Pokémon damaged *by this attack* is not added (fixed set).

**Unblocks (11):** me3-65 Diggersby, sv8-106 Flygon ex, sv8-28 Centiskorch (stronger.json), sv5-52 Electrode / Collateral Bolts,
sv6-83 Girafarig, me55-64 Mewtwo ex, sv8pt5-23 Vaporeon ex, mep-88 / me5-56 Zarude (+F31), sv9-87 Hop's Sandaconda, sv10-76 Manectric.

### F35. Damage-counter targeting (M)

**JSON:**
```json
{"op":"PlaceCounters","n":3,"targets":2}                    // Mimikyu ex Mischievous Hands (stronger.json); TR Crobat ex Biting Spree n:2 targets:2
{"op":"PlaceCounters","n":2,"per_x":true}                   // Sinistcha ex Re-Brew (n × X on 1 Pokémon)
{"op":"CountersToHp","hp":50,"where":"Active"}              // Hisuian Zoroark, Medicham ex Chi-Atsu (50), Dastardly Jab (10)
{"op":"CountersToHp","hp":100,"where":"EachBench"}          // Palossand ex Barite Jail
```

**Semantics:**
- `PlaceCounters.targets: k` (default 1). Like `DamageMulti`:
  - k distinct `PickSlot`s accumulated in `mhits`;
  - the minimum is min(k, legal targets);
  - then n counters on each.
- `per_x`: n × X. Counters are not damage (§7): no W/R, no boosts, no reductions, not damage prevention.
- Counters **are** effects (`counters_ok`: Mist / Hide 'n' Sneak / Battle Cage).
- `CountersToHp`: counters = max(0, (remaining HP − hp) / 10), placed (not damage). `EachBench` evaluates each Benched Pokémon
  separately and skips protected ones. HP read via `hp()` at that moment.
- Mimikyu ex becomes counters: remove it from `stronger.json`.

**State:** none. **Decisions:** the target picks (attacker).

**Bots:** `hint_distribute` / `hint_best_target` (KO first). `attack_estimate`: counters × 10 per target, with no W/R.

**Tests:**
- Mimikyu vs a Weakness-Psychic Active: 30 (not 60) (§7 T1).
- Biting Spree can't pick the same Pokémon twice.
- Chi-Atsu on a 200-HP Active with 30 damage → 120 counters' worth: remaining HP 50.
- Barite Jail skips Benched Pokémon already ≤ 100 and skips a Mist Energy holder.
- Re-Brew with 13 Grass Energy → 26 counters, and the 13 Energy are shuffled into the deck.

**Unblocks (7):** sv9-69 Mimikyu ex (stronger.json), sv10-122 TR Crobat ex Biting Spree, sv6-23 Sinistcha ex (+F32/F46),
me55-123 Hisuian Zoroark, sv7-80 Medicham ex, sv6-117 (Dastardly Jab), sv8-91 Palossand ex.

### F36. Damage modifiers (L)

**JSON:**
```json
stadium {"op":"StadiumReduce","amount":30,"filter":{"type":"Metal"}}                         // Full Metal Lab
stadium {"op":"StadiumReduce","amount":30,"filter":{"owner":"Steven"}}                      // Granite Cave
stadium {"op":"StadiumReduce","prevent":true,"filter":{"rule_box":false},"attacker":{"ex":true}}  // Neutralization Zone
passive {"op":"PassiveReduceAll","amount":50,"filter":{"has_energy":"Water"}}                // Aurorus Tundra Wall (no_stack)
passive {"op":"PassiveReduceAll","amount":30,"filter":{"has_energy":"Metal"}}                // zsv10pt5-63
passive {"op":"PassiveReduceAll","prevent":true,"attacker":{"energy_le":2},"bench_only":true} // Bastiodon Ancient Bulwark
passive {"op":"PassivePreventIfGe","n":200}                                                  // Drednaw
passive {"op":"PassiveWeakenOpp","amount":30}  + Require SelfActive                          // Pyroar Intimidating Fang, Antique Jaw Fossil
passive {"op":"PassiveWeaknessMult","factor":3,"where":"BothActive"} + Require InPlayHas Volbeat  // Illumise
passive {"op":"PassiveIgnoreEffects"}                                                        // Walking Wake ex Azure Seas (lockable)
passive {"op":"PassiveHpAll","amount":40,"filter":{}}                                        // Ludicolo Vibrant Dance (no_stack)
passive {"op":"PassiveTypes","types":["Fighting","Metal"]} + Require SelfHasCard Future Booster  // Iron Treads Dual Core
{"op":"DefenderWeakness","etype":"Colorless"}                                                // Oranguru, Overwriting Bolt (`etype` per card)
{"op":"BoostNext","amount":150}                                                              // Rampardos ex Rowdy Hammer: my next turn, this Pokémon
{"op":"BoostNext","amount":50,"this_attack":true}                                            // Pecharunt Mochi Rush
{"op":"BoostThisTurn","amount":120}                                                          // Feraligatr Torrential Heart (ability, after SelfCounters 5)
{"op":"DefenderVulnerable","amount":100}                                                     // Stunfisk Pouncing Trap: during my next turn, +100 after W/R
{"op":"Shield","damage":true,"attacker":{"ex":true},"team":{"future":true},"while_active":true}  // Miraidon C.O.D.E.: Protect
tool/energy {"op":"ToolShield","damage":true,"where":"Bench"}                                // Shadowy Darkness Energy (holder Darkness)
```

**Semantics (the order is the §3.0 order, with new steps marked ★):**
1. Base + pass-0 scalers.
2. Attacker "+N" to the opponent's Active: Tool / Energy `ToolDamage` (F41), `TurnBonus`, `PassiveBoost` (× `per` Count,
   stacking rule), StadiumBoost, ★`BoostNext` / `BoostThisTurn` (slot `dm_boost_turn/amt`, `this_attack` → only attack index
   `dm_boost_atk`). Then "−N" on the attacker: `WeakenDefender`, `damage_minus`, ★`PassiveWeakenOpp` (the opponent's working passive,
   attacker = their Active, before W/R, applies to all its attacks' damage to any target: "attacks used by your opponent's Active Pokémon do 30 less").
3. Weakness: ★`weakness_of` returns the `DefenderWeakness` type while `dm_weak_turn >= turn` (set to `turn + 2`, "until the end of
   your next turn"; cleared by `clear_attack_effects`). ★Multiplier = 3 under a working `PassiveWeaknessMult` (Actives only), else 2.
   ★Types: `ptypes(q, s) -> u16` mask (PassiveTypes) is used for the attacker's type (W/R) and type filters (P1's `pmatch` calls `ptypes`).
4. Resistance.
5. Unless the attack ignores effects (`IgnoreEffects` flag ★or a working `PassiveIgnoreEffects` on the attacker): the defender's
   −N (existing + ★`StadiumReduce{amount}` + `PassiveReduceAll` with live filters / `attacker` filter / `bench_only` holder position)
   and prevention (existing + ★`StadiumReduce{prevent}`, ★`PassivePreventIfGe` (compares the damage *after* steps 1–5 −N, i.e. "if that
   damage is 200 or more" = the final amount), ★team `Shield` (slot `shield_team_ref` on the attacker's owner: Player field
   `team_shield_{turn,ref,uid}`; `while_active`: ends if that uid is not the Active), ★`ToolShield` (holder position)).
6. ★`DefenderVulnerable`: +amount after W/R (slot `dm_vuln_turn = turn + 2`, `dm_vuln_amt`; it is an effect on the defender from the
   attack, so it is fx-checked when applied, and it is not affected by IgnoreEffects. It *adds*, so apply it before the ≥ 0 clamp and after step 5).
7. ≥ 0; then the existing coin prevention, survive, on-damaged queue.
- `PassiveHpAll`: `hp()` adds it for matching Pokémon of the holder's side (`no_stack` → once).
- `hp_mod` flag.

**State:**
- Slot: `dm_boost_turn u16, dm_boost_amt u8 (tens), dm_boost_atk u8, dm_weak_turn u16, dm_weak u8, dm_vuln_turn u16, dm_vuln_amt u8` (11 B).
- Player: `team_shield_turn u16, team_shield_ref EffRef, team_shield_uid u8` (7 B).

**Decisions:** none.

**Bots:**
- `attack_damage` is shared by the bots (pure), so `attack_estimate` / `best_attack_damage` see everything.
- `evaluate`: a pending `BoostNext` adds `amount × 0.5` to the attacker's threat.

**Tests:**
- One per op with a synthetic pool, plus real cards:
  - Full Metal Lab −30 for both players' Metal Pokémon;
  - Neutralization Zone vs an ex attacker on a non-Rule-Box Pokémon = 0, and on a Rule Box = full;
  - Drednaw: 190 goes through, 200 is prevented, and 200 after a −30 Full Metal Lab (170) goes through;
  - Pyroar −30 before Weakness (60 → (60−30)×2 = 60);
  - Illumise ×3;
  - Oranguru: a Colorless attacker gets Weakness ×2 on the next turn only;
  - Rampardos +150 next turn only;
  - Stunfisk: the Defending Pokémon takes +100 next turn;
  - Walking Wake ignores Full Metal Lab and a `Shield`;
  - Ludicolo ×2 = +40;
  - C.O.D.E. Protect ends when Miraidon retreats;
  - Shadowy Darkness Energy protects only on the Bench.

**Unblocks (20):** sv8-156 Oranguru, me2pt5-143 Pecharunt, me5-45 Rampardos ex, me1-24 Pyroar, me55-4 Illumise, sv8-69 Miraidon,
me55-40 (Overwriting Bolt), me2pt5-62 Stunfisk, zsv10pt5-63, mep-85 Bastiodon, me3-24 Aurorus (Tundra Wall), sv7-44 Drednaw,
sv5-41 Feraligatr, sv8pt5-178 Walking Wake ex (ability), Full Metal Lab, Granite Cave, Neutralization Zone, sv9-37 Ludicolo,
sv5-118 Iron Treads, Shadowy Darkness Energy.

### F37. Retaliation and damage memory (M)

**JSON:**
```json
ability OnDamaged {"active_only":true, effects:[{"op":"CountX","count":{"k":"EnergyUnits","where":"Self","etype":"Grass"}},{"op":"DamageAttacker","amount":30,"per_x":true}]}  // Chesnaught Needly Armor; Orthworm ex (Metal, 20)
{"op":"RetaliateNext","equal":true}                                       // Zamazenta Strong Bash
ability OnDamaged {"watch":{"type":"Darkness"},"active_only":true, effects:[{"op":"DamageAttacker","amount":10}]}  // Spiritomb (any of my Active Darkness Pokémon)
tool on_damaged [{"op":"DamageAttacker","amount":120},{"op":"DiscardSource"}]                // Deluxe Bomb
tool on_damaged {"cond":{"c":"Cmp","a":{"k":"X"},"op":"Ge","b":240}, "attacker":{"mega":true,"ex":true}} + holder {"mega":false}  // Tremendous Bomb
tool on_damaged {"ko_only":true,"cond":{"c":"SelfMatch","filter":{"retreat":4}}} [MoveEnergy{from Self, to OwnBench, n:3, upto, filter Basic}]  // Heavy Baton
attack: BonusDamage via Count DamageTakenLastTurn: [{"op":"CountX","count":{"k":"DamageTakenLastTurn"}},{"op":"PerX","per":1}]  // Mega Heracross ex
```

**Semantics:**
- `deal_attack_damage` records the final damage per target:
  - `Slot.dm_taken_turn = turn`, `dm_taken += amount` (tens, saturating u8);
  - the pend record gains the amount (`pend_amt[6]` in AttackCtx).
  - "During the opponent's last turn" = `dm_taken_turn == turn − 1`.
- In pass 2 (`resolve_pend`), before each source runs, X = the damage done to that Pokémon (tens × 10 → stored /10, `X` holds tens:
  document `Cmp X ≥ 24` for 240; or make the cond compare `X*10`).
  - **Decision: X holds the damage / 10, and `Count DamageTakenLastTurn` returns damage / 10 too. `PerX{per:10}` = +damage.**
  - This avoids u8 overflow.
- `RetaliateNext{equal}`: `retal_n` = 0xFF sentinel → counters = that hit's damage / 10.
- `DamageAttacker.per_x`: amount × X.
- `DiscardSource`: discards the Tool / Energy whose list is running (identified by the trigger source in `psrc`). "If you placed any
  damage counters in this way" → `DiscardSource` runs only if the previous `DamageAttacker` placed > 0 (it is skipped when the attacker
  is gone / protected: `x_placed` flag).
- Tool `on_damaged` gains `cond`, `attacker` (filter via `pmatch_attacker`), `ko_only` (the same fields as OnDamaged abilities).
- OnDamaged `watch: filter`: the ability triggers for a damaged Pokémon of its owner matching `watch` (with `active_only` → the
  Active), instead of only itself. The holder itself is not required to be damaged or Active.

**State:** Slot `dm_taken_turn u16, dm_taken u8`. AttackCtx `pend_amt [u8; 6]`.

**Decisions:** Heavy Baton's MoveEnergy picks (the holder's owner). Others none.

**Bots:**
- `attack_estimate` subtracts retaliation (`DamageAttacker` × X expectation) from the attacker's value when the defender has these.
- That is one helper, `bots::retaliation(pool, g, p, q, dmg)`.

**Tests:**
- Chesnaught with 3 Grass → 9 counters on the attacker.
- Zamazenta hit for 180 → 18 counters.
- Deluxe Bomb discards itself only when the counters were placed.
- Tremendous Bomb: 230 → nothing, 240 → 12 counters, and a non-Mega attacker → nothing.
- Spiritomb triggers for my Active Darkness Pokémon even when Spiritomb is Benched.
- Mega Heracross: +the damage it took last turn, and 0 if it was not attacked.

**Unblocks (8):** me2-4 Mega Heracross ex, me4-7 Chesnaught, sv7-110 Orthworm ex, sv10-146 Zamazenta, Deluxe Bomb, Tremendous Bomb,
me1-87 Spiritomb, Heavy Baton.

### F38. Pokémon Checkup modifiers (S)

**JSON:**
```json
{"op":"Status","status":"Poisoned","counters":4}                              // Tormenting Poison (4), Crobat Poison Fang (2), TR Nidoking (8), Pernicious Poison (16)
passive {"op":"CheckupExtra","status":"Poisoned","n":5,"side":"Opp","active_only":true}   // Pecharunt svp-129 (holder Active)
passive {"op":"CheckupExtra","status":"Burned","n":3,"side":"Opp"}                       // Magmortar
passive {"op":"CheckupExtra","n":2,"side":"Opp","filter":{"stage":0},"active_only":true} // TR Tyranitar Sand Stream (no status: every matching Pokémon)
stadium {"op":"CheckupExtra","status":"Poisoned","n":2,"side":"Both","filter":{"not_type":"Darkness"}}  // Perilous Jungle
```

**Semantics:**
- `Player.poison_n: u8` (default 1).
  - Set by `Status{Poisoned, counters}` (also `CoinStatus`, `OppStatus`, `StatusAttacker`).
  - A new Poisoning replaces the old amount (rules).
  - Cleared with the status.
- Checkup order:
  1. Poison `poison_n` + Σ extra-Poison;
  2. Burn 2 + Σ extra-Burn + flip;
  3. Sleep;
  4. Paralysis;
  5. then **ability counters** (Froslass and `CheckupExtra` without a status), in turn-player-first order.
- **Froslass fix** (reviewer A1, A2): `PassiveCheckupCounters` and `CheckupExtra`-from-abilities are *effects of the holder's Ability*:
  - each target passes `counters_ok(pool, fx::ABILITY, owner, r, s)` when the target is the opponent's (Hide 'n' Sneak, Battle Cage on the Bench);
  - one placement **per working copy** (not `max`), unless `no_stack`. Froslass has no clause, so 2 Froslass = 2 counters each.
  - The holder's own Pokémon are also hit by Froslass ("each Pokémon with an Ability (both yours and your opponent's)"). Own-side
    placements are not prevented by the owner's own shields (`by == q`).
  - Stadium extras are not Ability effects (kind STADIUM, never prevented).
  - The poison / burn base counters are **not** effects of attacks (§7 T10).
- `CheckupExtra.active_only`: the holder must be the Active (Pecharunt, TR Tyranitar).

**State:** Player `poison_n u8`.

**Bots:** `evaluate` already reads status. Poison value × `poison_n`.

**Tests:**
- Tormenting Poison: 4 counters per Checkup until cured; a re-Poison by a normal Poison → 1.
- Perilous Jungle + Pecharunt: a non-Darkness Poisoned Active takes 1 + 2 + 5.
- 2 Froslass: 2 counters on each Pokémon with an Ability; none on a Hide 'n' Sneak Pokémon; none on an opponent's Benched Pokémon under Battle Cage; own Benched still hit.

**Unblocks (8 + fix):** sv6pt5-29 Crobat, svp-129 Pecharunt, dlr-59 (Tormenting Poison), sv10-119 TR Nidoking ex, me4-65 (Pernicious Poison),
sv10-96 TR Tyranitar, sv9-21 Magmortar, Perilous Jungle; fix sv6-53 Froslass (stronger → exact).

### F53. Coin re-flip (S, optional)

Tool `{"op":"ToolReflip","once_per_turn":true}` (Backtrack Badge, holder Colorless):
- After pass 0, if the attack flipped coins (`atk.flips > 0`, counted by `Flip` / `Coin*` in pass 0) and a working ToolReflip is
  attached, the attacker gets a YesNo.
- Yes → reset `atk.dmg = base, flags, on, idx = 0, pass = 0`, keep the RNG going, and re-run pass 0 (all flips again).
- Pass-1 coins are not covered: "after you flip any coins for an attack" means all of them. To include those, snapshot
  `AttackCtx` + the RNG state at pass-1 start too. Deferred: no current Colorless attacker flips in pass 1.
- 1 card. Effort S. Land it last in P2 if time allows.

---------------------------------------------------------------------------------------------------

## 6. P5: attached cards, Trainers, fossils, small ops (44 cards; 31 + 13; + 14 fixed)

### F54. Trainer legality from public zones (S, high priority)

**Rule:** a Trainer can't be played if its effect would do nothing **because a public zone has nothing to act on**. Deck searches
stay playable (the deck is hidden), and so do draws and shuffles.

**Semantics (automatic, no per-card JSON):**
- `trainer_playable(pool, p, d, list) -> bool`, called once in `legal_main`'s Trainer branch (after `requires_ok`).
- Walk the effect list up to the first effect that is a **required pick or target** (skip `Require` / `Optional` / Draw /
  deck-only ops):
  - `Search` / `Attach` / `RecoverEnergy` / `RecoverPokemon` / `BenchFromDiscard` / `SwapFromDiscard` from `Discard`:
    ≥ 1 card matching the filter in my discard pile (`Attach` also needs ≥ 1 legal recipient);
  - `Attach` / `AccelFromDiscard` to Pokémon: ≥ 1 legal recipient (`to` rules);
  - `Heal` / `HealAll`: ≥ 1 damaged matching Pokémon (existing `OwnDamaged` target covers Potions);
  - `DiscardTools` / `DiscardTargetTool`: ≥ 1 Tool in play on `sides` (new cond `{"c":"ToolInPlay","side":"Me|Opp|Both"}` for Require use);
  - `MoveEnergy` / `DiscardEnergy` from Pokémon: ≥ 1 legal holder with a matching card;
  - Trainer `target` kinds already require a legal target (unchanged).
- If the first required effect is a deck search (or any hidden-zone op), the card is playable.
- "Required" = not after an `Optional`. Every effect of `modes` is checked per mode (an unplayable mode is just not offered).

**Bots:** none (fewer legal moves).

**Tests:**
- Night Stretcher with an empty discard pile → not legal; with a Pokémon there → legal.
- Ultra Ball with no Pokémon in deck → legal.
- Tool Scrapper with no Tools in play → not legal.
- Rosa's Encouragement with no Benched recipient → not legal.
- Regression: the 14 cards below.

**Fixes (14, stronger → exact):** Night Stretcher, Lana's Aid, Sacred Ash, Miracle Headset, Energy Recycler, Tarragon, Max Rod,
Energy Retrieval, Super Rod, Wondrous Patch, N's PP Up, Rosa's Encouragement, Philippe, Tool Scrapper. (Glass Trumpet / Iono /
Salvatore stronger encodings are data fixes, applied by the coordinator. Glass Trumpet uses the existing `Attach.distinct_targets`.)

### F45. Heal v2 (S)

**JSON:**
- `HealAll{amount | full: true, where?, filter?, side?: Me|Both}` (Leavanny / TR Healing Wrapping `{stage:0}`; Mega Floette ex
  `side: Both`; Dachsbun ex `full, filter {evolution}` then `DiscardEnergy{who: "SelAll", all: true}`). The healed Pokémon (damage > 0
  before) go into Sel; X = number healed.
- `Heal{amount | full, target: "Choose", where: "Bench", filter}` (Whimsicott Healing Fluff `full, where Bench`; Scream Tail Supportive
  Singing `filter {ancient}`, `where Bench`).
- `DiscardEnergy.who: "SelAll"`: every Pokémon in Sel (one holder at a time, auto when `all`).

**Semantics:**
- Healing the opponent's Pokémon is an effect of my attack (fx-checked per target) and is blocked by their `PassiveNoHeal` only for the Active (F42).
- `Sel` holds up to 9 slots (exists).

**Tests:**
- Gentle Light heals both sides 30.
- Dachsbun heals only Evolution Pokémon and discards Energy only from those that were damaged.
- Healing Fluff can't pick the Active.

**Unblocks (5):** rsv10pt5-3, mep-19 Whimsicott, sv7-67 Dachsbun ex, me4-35 Mega Floette ex, sv5-77 Scream Tail.

### F48. Item cards played as Pokémon: Antique Fossils (M)

**JSON (trainers):**
```json
"Antique Jaw Fossil": {"play_as": {"hp":60,"type":"Colorless","no_retreat":true,"status_immune":true,
   "ability":{"name":"Intimidating Jaw","trigger":"Passive","effects":[{"op":"Require","cond":{"c":"SelfActive"}},{"op":"PassiveWeakenOpp","amount":30}]}}}
"Fossil Quarry": {"action":[{"op":"Require","cond":{"c":"BenchSpace"}},{"op":"Search","n":2,"filter":{"kind":"Item","name_has":"Antique"},"dest":"Bench"}]}
```

**Semantics:**
- At load, each `play_as` Item gets a **twin CardDef** (`kind: Pokemon`, stage 0, the given hp / type / ability, `retreat` 255 = can't
  retreat, `status_immune`), with `Item.play_as = twin id` and `twin.twin_of = item id`.
  - The twin keeps the Item's `name_id`, so evolution `from` names ("Antique Dome Fossil" → Kabuto) match. Build_pool imports
    `evolvesFrom` names as usual.
- In play the slot holds the twin. Every in-play rule (filters, Prize count 1, Pokémon checks) sees a Basic Colorless Pokémon.
- In every zone (hand, deck, discard, Prizes) the card is the Item. `remove_from_play`, `ToHand` and evolution stacks map the twin back
  to the Item id. Item searches / Ultra Ball filters see an Item.
- Legal actions:
  - `PlayBasic(h)` for a `play_as` Item while there is Bench room (also during setup: **not** allowed, Items can't be played during setup);
    it counts as playing an Item (item lock applies, and "number of Items played" if it is ever tracked);
  - a new `Action::DiscardFossil(slot)` ("At any time during your turn, you may discard this card from play"). It is a Main-phase action
    that discards it with its attached cards and gives no Prizes. If it was the Active, the owner promotes.
- `Search{dest: Bench}` of a `play_as` Item puts the twin onto the Bench (Fossil Quarry).

**State:** none (CardDef only).

**Bots:**
- `score_move` for PlayBasic of a fossil = a normal Basic with 60 HP (it is an evolution base).
- DiscardFossil scores low unless it is the Active and would be KO'd for a Prize (rare). Default −50.

**Tests:**
- A Jaw Fossil in play has 60 HP, can't retreat, is not affected by Poison, and gives −30 as the Active.
- Kabuto evolves from Antique Dome Fossil.
- Discarding the Active fossil forces a promotion and no Prize.
- Ultra Ball can't take a fossil from the deck, but Fossil Quarry can.

**Unblocks (8):** Antique Armor / Cover / Jaw / Plume / Root / Sail / Skull Fossil, Fossil Quarry.
(The fossil Pokémon lines themselves: their encodings already reference `evolvesFrom` "Antique … Fossil".)

### F50. "Before doing damage" Tool discards (S)

**JSON:**
- `[{"op":"BeforeDamage","n":1},{"op":"DiscardTools","who":"OppActive","all":true}]` (Larvesta-type Gnaw Through, Peck Off,
  Annihilating Anchor, Reaping Dash, N's Joltik Zapping Short `[…, SkipUnless XGe 1, Status Paralyzed]`).
- Melmetal Reforged Axe: `[BeforeDamage 2, DiscardTools{who:"Self", all:true}, FailUnless XGe 1]`.

**Semantics:**
- `DiscardTools.who: ESlot` (when present it overrides `sides`) + `all: true` (no choice). X = Tools discarded.
- It is an effect: fx-checked on the opponent's Pokémon (the Mist Energy holder keeps its Tool).

**Tests:**
- Peck Off removes the Active's Tool before damage, so Cape-type HP is gone first (60 + damage KO case).
- Melmetal without a Tool does nothing.

**Unblocks (6):** sv10-158, zsv10pt5-15 Mow Rotom, sv8-10 Dhelmise, sv7-8 (Reaping Dash), sv9-49 N's Joltik, sv7-104 Melmetal.

### F51. Attach / move v3 (S)

**JSON / semantics:**
- `Attach` accepts **Tool** cards (`filter: {kind: Tool}`). The recipient must have no Tool (`tool == NONE`, or a free second
  Tool slot when Multi Adapter is supported). Farfetch'd: `OnBench [Attach{from: Deck, n: 1, filter: {kind: Tool}, to: {where: Self}}]`.
- `Attach.each_target: true`: exactly one card to each legal recipient. The recipient order is the player's: the per-card recipient
  pick has min = remaining recipients. The cards are picked per recipient. "Attach a Basic Fighting Energy … to each of your Benched
  Pokémon" (Mudsdale Mud Stock) and Reboot Pod ("each of your Future Pokémon") → no early stop while cards and recipients remain.
- `MoveEnergy.one_target: true`: the recipient is picked once (before the first card), then the cards (Yanmega ex Jet Cyclone n:3;
  Miraidon Photon Cord `upto` 2 Basic Lightning, as OnDamaged `{active_only, ko_only}`: the existing trigger, so the attack's Pokémon
  is still in play in pass 2).
- **Rule fix (reviewer T/E):** Special Energy `on_attach` ("when you attach this card from your hand") fires on **every** attach from
  hand, not only `Action::Attach`. `attach_energy(…, from_hand: bool)`. Effects (`AttachFromHand`, `Attach{from: Hand}`) pass `true`.
  The trigger runs after the attaching effect finishes (pushed as a `Resume` after the current list: it uses the existing RunYesNo path
  for `optional`). Shared hook with F43's `OppAttachFromHand` / `OwnAttachFromHand` emit. **Coordinate:** P5 adds the
  `from_hand` parameter, and P3 calls `emit` from it. If P3 merges first it adds the parameter; the other rebases (a one-line conflict).

**Tests:**
- Mud Stock with 3 Benched and 5 Fighting in the discard pile attaches exactly 3, one each.
- Jet Cyclone puts all 3 on one Benched Pokémon.
- Jet Energy attached by an Ability switches.

**Unblocks (6):** sv6-132 Farfetch'd, sv5-92 Mudsdale, Reboot Pod, sv10-3 Yanmega ex, mep-82 / me5-28 Miraidon; + Enriching /
Telepathic Psychic / Jet (rule fix).

### F52. Source-scoped prevention and lock scopes (S)

**JSON / semantics:**
- `PassivePreventEffects.from` accepts `"Items"`, `"Supporters"` (P0's `fx_kind` returns ITEM / SUPPORTER for list 0 / modes).
  `fx_blocked` gains these kinds. A Trainer's effects on my Pokémon (gusts, energy discards, switch-outs, counters) are prevented.
  - Rhyperior Wide Wall `{from:["Supporters"], all_mine: true, active_holder: true}`: prevents on all my Pokémon while Rhyperior is Active.
  - Cetitan ex `{from:["Items","Supporters"]}` on itself.
  - Only effects done *to* the Pokémon: draws etc. are unaffected.
- `PassiveAbilityLock.where: "Bench"` + `bench_holder: true` (Gastrodon Sticky Bind: while on the Bench, Benched Stage 2 Pokémon of both
  sides have no Abilities). In `ability_off`.
- Tool `ToolStatusImmune{statuses?}` (Ancient Booster Energy Capsule: + `cure_if_immune`) in `status_immune()`.
- Energy `"boomerang": "Hand"` (Nitro Fire Energy: when discarded by an effect of its holder's attack, it goes to the hand instead
  of being re-attached). In `energy_discarded`, the Boomerang path pushes to the hand.
- Rotom ex me2-29 Multi Adapter (2 Tools on "Rotom" Pokémon): `Slot.tool2: u16`, plus `attached_effects` includes `tool2`. When the
  ability stops working, the owner discards down to 1 (a `Choose`). **Optional: 1 card, +2 B × 18.** Implement last.

**Tests:**
- Boss's Orders can't gust a Benched Pokémon while Rhyperior is my Active; Ultra Ball draws are unaffected.
- Cetitan ex can't be gusted by Prime Catcher but can be by an ability gust.
- Gastrodon on the Bench turns off a Benched Stage 2's Ability but not an Active one's.
- Ancient Booster cures Poison at once.
- Nitro Fire returns to hand after a self-discard attack.

**Unblocks (6):** sv7-76 Rhyperior, sv10-65 Cetitan ex, sv8-107 Gastrodon, Ancient Booster Energy Capsule, Nitro Fire Energy, me2-29 Rotom ex.

---------------------------------------------------------------------------------------------------

## 7. Rules tests: damage counters vs damage (one unit test per rule)

These go in `tests/features.rs` (section "R5 counters"), using real cards where they are in the pool (Mist Energy, Rocky Fighting
Energy, Battle Cage, Shaymin sv10-10 Flower Curtain, a Hide 'n' Sneak Pokémon) and synthetic SYN5 cards otherwise.
Each test builds a fixed state, runs one action and asserts `damage` / legality. **Owner: P2** (it owns `counters_ok` and the
pipeline). P0 lands the skeleton with `#[ignore]` on tests needing P2 / P4 ops.

| # | Rule | Test |
|---|---|---|
| T1 | Counters ignore Weakness | PlaceCounters 3 (Gengar ex Chaotic Pain style) on an Active weak to the attacker → exactly 30 (Mimikyu ex after F35, too) |
| T2 | Counters ignore Resistance | the same with Resistance −30 → 30 |
| T3 | Counters ignore +damage | the attacker has a Tool `ToolDamage 30`, a `TurnBonus 30`, a Garganacl `PassiveBoost`, Voltaic Lightning Energy → still 30 |
| T4 | Counters ignore reductions | the defender has `PassiveReduce 30`, `ReduceDamageNext 50`, `ToolReduce`, Full Metal Lab, `TeamReduceNext` → still 30 |
| T5a | Tera Bench protection is damage-only | `PlaceCounters{where: Bench}` may pick a Benched Tera Pokémon and places the counters; `Snipe` can't pick it |
| T5b | Shaymin Flower Curtain is damage-only | under `PassiveBenchShield{damage}` a non-Rule-Box Benched Pokémon gets counters from an attack |
| T5c | Damage-only Shield doesn't stop counters | a defender with `Shield{damage: true}` (e.g. C.O.D.E. Protect vs ex / Crown Opal) takes counters from that attacker |
| T5d | **Note on Dig / Protect** | the brief lists Dig / Protect as damage-only. Their printed text is "prevent all damage from **and effects of** attacks", and the engine encodes them as `Shield{damage, effects}` (R3 note). So they **do** stop counters from attacks. The test asserts that a Dig-shielded Pokémon is not a legal counter target for an attack, and that an Ability placing counters (e.g. Cursed Blast) still can. If the intent was a damage-only Protect card, T5c covers it. |
| T6a | Mist Energy stops counters from attacks | a Mist holder is not a legal pick for an attack's PlaceCounters / DistributeCounters / CountersEach (skipped) |
| T6b | … but not from Abilities | an Ability placing counters (Dusknoir-style Cursed Blast / Munkidori Adrena-Brain move) targets the Mist holder |
| T6c | Rocky Fighting Energy only on a Fighting holder | a Fighting holder is protected, a Colorless holder is not |
| T7 | Hide 'n' Sneak stops both | a Hide 'n' Sneak Pokémon (Benched) is not a legal counter target for attacks **or** Abilities; Froslass Checkup skips it (F38) |
| T8a | Battle Cage stops Bench counters from attacks and Abilities | the opponent's attack PlaceCounters / ability counters can't pick my Benched Pokémon; my Active still can be picked |
| T8b | Battle Cage doesn't stop own effects / damage | my own `PlaceOwnCounters` on my Bench works; `Snipe` damage to the Bench is unaffected |
| T9a | Moving counters onto a Pokémon is an effect | `MoveCountersChoose` (Alakazam attack) can't choose a Mist holder as the destination; `MoveCounters` from an Ability (Munkidori) can't choose a Hide 'n' Sneak Pokémon |
| T9b | … and Battle Cage blocks a Benched destination | Munkidori can't move counters onto the opponent's Benched Pokémon under Battle Cage |
| T10a | Checkup Poison / Burn counters are not attack effects | Poison the Active, then attach Mist Energy → the next Checkup still places 1 counter (and Burn 2) |
| T10b | Inflicting a condition is an attack effect | an attack's Poison on a Mist holder does nothing; `CoinStatus` likewise |
| T11a | A non-damage KO is an effect | `KnockOut` (Abyss Eye / Euclase) does nothing to a Mist holder / Hide 'n' Sneak holder |
| T11b | A non-damage KO ignores damage-only protection | it does KO a Benched Tera (Euclase target), a `Shield{damage}` holder, a `PassiveImmune` holder; `PassiveSurvive` / Focus-style survival doesn't trigger; Prizes are taken |
| T12 | Checkup Ability counters are Ability effects | Froslass: none on a Hide 'n' Sneak Pokémon, none on the opponent's Bench under Battle Cage; 2 Froslass = 2 counters (F38) |
| T13 | Counters don't trigger on-damaged | `PlaceCounters` on a Rocky Helmet / Heatran-style `OnDamaged` holder → no trigger; the attack's damage would |
| T14 | `atk_hit_turn` is not set by counters | after PlaceCounters, `KoLastTurn{by_attack}` stays false if the Pokémon is KO'd by counters |

---------------------------------------------------------------------------------------------------

## 8. State budget (R5)

| Where | Added | Bytes |
|---|---|---|
| Slot (×18) | P3: `lk_turn u16, lk_bits u8, atk_lock_perm u8, trap_n u8`; P2: `dm_boost_turn u16, dm_boost_amt u8, dm_boost_atk u8, dm_weak_turn u16, dm_weak u8, dm_vuln_turn u16, dm_vuln_amt u8, dm_taken_turn u16, dm_taken u8`; P5 (opt): `tool2 u16` | ≈ 22 → ≈ 400 total |
| Player (×2) | P3: `atk_lock_turn, atk_lock_ref, supporter_lock_turn, trainer_coin_turn, delayed[3], n_delayed`; P2: `poison_n, team_shield_*`; P4: `prize_up, peek_opp, prize_seen` | ≈ 55 → 110 |
| Game | P3: `trigq[6], n_trig, ev_side, ev_slot`; P4: `info_dirty`; P1/P0: `fx_self` | ≈ 45 |
| AttackCtx | P0: `on: u64` (+4); P2: `pend_amt[6]`, `flips`, `x_placed` | ≈ 12 |
| Resume | `end: u8` (+1 × 2) | 2 |

Total ≈ +570 B: Game ≈ 3.2 KB (R4) → ≈ 3.8 KB. Still fixed-size `Copy`, no heap. Copy cost: measure.
- Fallback if games/s drops > 5 %: move the P2 `dm_*` slot fields into a `Player.dm: [SlotDm; 9]` indexed by slot. They are used only behind `feat.dmg_mod`.

New `Pool.feat` flags:
- `stack_dedup` (any `no_stack`);
- `xfilter` (any SRef);
- `counts`, `delayed`, `locks2`, `triggers2`, `retreat2`, `checkup_mod`, `dmg_mod`, `dmg_memory`, `prize_mod`;
- `opp_actions`, `fossils`, `tool_attacks`, `energy_effects`, `info_ops`.

Every new scan is behind one of them.

---------------------------------------------------------------------------------------------------

## 9. Data pass (after all merges): existing ops the agents missed, and cross-package cards

**Existing ops (no engine work; re-encode now or in the data pass):**
- **Round 4 ops now exist** (`needs-R4` notes are outdated; data only once R4 lands):
  - EvolveFromDeck: sv6-135 Eevee, sv10-115 TR Nidorina, dlr-49, sv10-95, sv8-7 Vivillon Evo-Powder, zsv10pt5-39 / zsv10pt5-38 Cellular,
    me2pt5-85, sv5-133 Pidove (+F31);
  - PassiveEvolveEarly: rsv10pt5-8 Shelmet, me3-27 Luxio;
  - Devolve: me4-47 Claydol, me55-69, sv8pt5-34 Amazez, sv8-95;
  - CopyAttack: sv10-150 TR Persian ex (`from: OppTop`), me5-54 Thievul (`OppInPlay` + `Require Cmp Hand == 0`), me2pt5-75 Clefable
    Metronome (`OppActive`), sv5-84 (previous Evolutions: CopyAttack from the evolution stack, `from: "Stack"` if R4 lacks it, else F25 extension in P4);
  - Trigger::InHand / BenchSelfFromHand: dlr-88 Talonflame ex, sv7-101 Klinklang;
  - me4-38 Phantump (evolve from hand via ability: `EvolveFromHand` is not in R4; add to P3 F43 as `{"op":"EvolveSelfFromHand"}` if
    R4 lacks it; 1 card);
  - reviewer A / B: sv7-58 Slowking `CopyAttack{MillTop, filter {kind Pokemon, rule_box false}}`, sv8pt5-75 Eevee ex `PassiveEvolvesInto`,
    sv8pt5-74 Eevee `PassiveEvolveEarly`, me55-66 Mew ex `PassiveUseBenchAttacks` + `Optional SwitchSelf`, N's Zoroark ex, TR Mimikyu,
    Ethan's Sudowoodo, Zoroark, Dwebble (outdated approx).
- **Flygon ×2**: P0 (d) multi-trigger.
- **Miraidon Photon Cord ×2**: `OnDamaged{active_only, ko_only}` exists. Only `MoveEnergy.one_target` (F51) is missing.
- **Grimsley's Move**: `rest: "ShuffleBottom"` exists (the looked-at cards are shuffled under the deck).
- **Scream Tail ex Scream**: "only if you go second, during your first turn" = `Require MyFirstTurn` + `RequireNot WentFirst` (both exist).
  Only the Supporter lock (F42) is new.
- **Abyss Eye ×2**: `KnockOut{OppActive}` exists. Only the condition (F31) is new.
- **TR Arbok**: `PassiveOppCantPlay{filter: {kind: Pokemon, has_ability: true, not_owner: "Team Rocket"}, active_only}`. Only `not_owner` (F31) is new.
- **Dedenne Tail Generator**: `Attach.per_x` exists. Only `CountX` (F32) is new.
- **Meddling Memo**: `HandToBottom` sets X and `DrawX` exists. Only `ByOpp` (F46) is new.
- **Optional + SelfEnergyToHand n:99** (batch4 quirk): use `DiscardEnergy{who: Self, all: true, dest: Hand}` until P0 (c) lands.
- **Masquerain Bug Out**: the F46 Bottom-`rest` fix.
- **MERGE CHECK me1-73 Hariyama**: new2's entry = batch4's ability (`OnEvolve [Gust]`, identical) + the Wild Press attack. Nothing is lost.
- **Beheeyem sv5-74** (reviewer nit): prefer `damage 0, PerInPlay 20`.
- **Bloodmoon Ursaluna, Pawmot, Mew ex** (reviewer B): data fixes with existing ops (`Attach{min 0}`, `Optional n:2`).
- **EFFECTS.md**:
  - remove "copying attacks / evolving from the deck" from "Not yet in the language" after R4;
  - document every R5 op in a "Round 5 additions" section (each package writes its own sub-section).

**Cross-package cards** (exact only after both packages merge):
- Sinistcha ex (P1 + P2 + P4), Zarude ×2 (P1 + P2), Gholdengo me55-108 (P1 + P4), Kingambit (P1 + P2), Lt. Surge's Bargain (P4 + P4),
  Jynx / TR Grimer / Amarys (P3 + P4), Pidove (P1 + R4), Exeggcute sv8-1 (P3 + R4), Antique Jaw Fossil ability (P5 + P2 `PassiveWeakenOpp`),
  Shadowy Darkness / Magnetic Metal / Rescue Board (P0 + P2 / P3), Chesnaught / Orthworm (P1 `CountX` + P2).

**Not planned (information / negligible):** dlr-48 Enamorus colour detail is in F32. sv8-68 Return Charge ("attached just before the
switch, same result") is already exact. Nothing else remains: after R5 every card in new1–new6 and `stronger.json` is exact. The
residual caveats are the §6 R4 ones plus bot-information limits for revealed cards (F49 / F56 reduce them). For batches 7–12
the only exception is Tyme (§10).

---------------------------------------------------------------------------------------------------

## 10. Batches 7–12 fold-in (194 approx / needs-R5 notes in `new7..12.json`, `trainers/new12.json`, `energy_new7.json`)

Every note was read against the printed text. Each card is assigned to the feature that already covers it. Where a card needs a
small extension of that feature, the extension is specified here (**bold** = new field / op / kind); it belongs to the same
package. Energy cards in `energy_new7.json` are the same four as `energy_new1.json` (F41 / F36 / F44 / F52, already counted).

### P1 additions (71)

**F31 extended filters (+24)**
- Opponent's Active has a (specific) Special Condition (`OppActiveMatch{status:[…]}`):
  - Confused: me5-52 Malamar Brain Crush, sv8-92 Mental Crush (Tapu Lele);
  - Poisoned: me4-52, zsv10pt5-55, sv6-109 Venoshock;
  - Burned: me2pt5-28, me1-22, sv5-37, sv5-28;
  - any: me2pt5-86 Assassin's Magic.
- Attacker-status shield: me5-7 Heatran Lava Wall, `Shield{attacker: {status:["Burned"]}}` read through `pmatch_attacker`.
- `attack: "Round"`: me2-77 Wigglytuff, zsv10pt5-21 Seismitoad, zsv10pt5-20 Palpitoad, zsv10pt5-19 Tympole
  (`CountX InPlay {attack:"Round"}`).
- Target filters:
  - zsv10pt5-46 Excadrill ex (Snipe `{damaged}`);
  - me5-50 Mandibuzz Bone Sniper (DamageAny `{has_card:{kind:SpecialEnergy}}`).
- Opponent's Active state:
  - rsv10pt5-47 Smack Down (`OppActiveMatch{resistance: Fighting}`);
  - me4-4 Chomp Whole (`{retreat: 0}`);
  - sv6-102 Assault Laser (`{has_card:{kind:Tool}}`).
- "A Benched X has damage counters" (`BenchHas{1,{name, damaged}}` / `{damaged}`): me2pt5-140 Pangoro, sv7-73 Marowak,
  sv5-96 Great Tusk, me3-46 Hawlucha.

**F32 counts (+47)**
- Cmp on Energy:
  - same Energy as the opponent's Active: sv8-160 Flamigo ex, sv10-100;
  - ≥ N typed Energy in play: sv6pt5-30 Absol (Darkness 3), me2pt5-25 Entei (Fire 4), me1-48 Raikou (Lightning 4), me2-26 (Water 4);
  - ≥ 2 Grass on self: sv10-60 Abomasnow (`EnergyUnits Self Grass`).
- Coin counts (`CoinCount{flips: Count}` / `until_tails`, no cap):
  - me3-25 Powerful Steam, rsv10pt5-58 Ruffians Attack, me2pt5-164 Work Rush, sv8pt5-82 Hyper Whirlpool, sv5-21 Powerful Needles;
  - sv8-3 Exeggutor (**Count kind `Sum{of:[…]}`**: Energy on both Actives);
  - me55-42 Pikachu Charge-Up Dash (`until_tails` + `Attach{per_x, upto}`);
  - sv10-80 TR Hypno (**`CoinCount{who: "Opp", count: "Tails"}`**: the opponent flips one coin per their Benched Pokémon, X = tails).
- Scalers:
  - sv7-6 Cradily (`Statuses`);
  - Tools: sv10-43 Heat Rotom, sv10-9 Mow Rotom, sv10-61 Wash Rotom Gadget Show, me2-72 Bronzong Tool Drop (`Tools side Both`);
  - me55-101 Galarian Meowth (`Hand Me`);
  - damaged own Pokémon: sv6-122 Aggron, me4-41 Horrifying Rondo (`InPlay {damaged}`), me2-48 Paldean Tauros
    (`{name_has:"Tauros", damaged}`);
  - Retreat Cost: me5-40 / sv9-73 Shadowy Knot, sv8-55 Gusting Collision (negative), zsv10pt5-50 Throh (negative);
  - negative per counter: me4-15 Mega Pyroar ex, sv6-2 Tangrowth (`Counters Self`, `PerX` −10 / −20);
  - me2pt5-13 Beautifly (`Hand Opp {kind Energy} reveal`), sv6-7 Sunflora (`EnergyUnits Opp All Fire`);
  - all of the opponent's counters: sv8-80 Neurokinesis, me4-39 Overwhelming Pain (`Counters side Opp where All`);
  - sv8-136 Palkia (`EnergyCards Self {kind BasicEnergy}`).
- **Count kind `PrizesTakenLastTurn{side}`**: Player `prize_mark u8` (Prizes at the start of the opponent's turn), set in
  `next_turn`. P1 adds this one line under its anchor. Card: me2pt5-122 Okidogi Settle the Score.
- HP scalers (**`PassiveHp{amount, per: Count}`**; parsed by P1 like `PassiveBoost.per`, multiplied in P2's `hp()`):
  zsv10pt5-49 Conkeldurr (per Fighting Energy), sv5-21 Brambleghast (per Prize taken).
- Conditions:
  - sv7-84 Gale Roundhouse (`Hand Opp ≤ 5`), sv5-54 Electivire Short-Circuit Knuckle (`InPlay Opp {type Water} ≥ 1`);
  - me1-18 Dhelmise Earthen Power (**`StadiumInPlay{mine: true}`**, reads the Stadium's owner). me1-18 is a **tournament card**
    (583/33, 583/40): **implement first**.
- Draw counts:
  - sv9-58 Mr. Mime Mimic (`[CountX Hand Opp, ShuffleHandDraw{n:0}, DrawX]`: X is captured before the shuffle);
  - Emma (`CountX Hand Opp {kind Pokemon} reveal`, `DrawX`).
- Costs:
  - sv7-45 Veluza (`CostLess per Discard {name Kofu}`);
  - **attack field `"cost_if": {"cond": …, "cost": ["Darkness"]}`** (the cost is that while cond holds; applied as CostSet in
    `attack_cost_of`): me1-85 Crawdaunt Cutting Riposte, sv8-113 Grapploct (both `SelfDamaged`).
- Mill-and-count: sv6-29 Magcargo ex Ground Burn (**`MillBoth{n:1, count:{kind:Energy}}`**: X = matching cards milled from both
  decks; then `PerX 140`).
- me55-120 Igglybuff (`InPlay where Bench {max_hp:30}`).

### P2 additions (37)

**F34 (+8)**
- **`DamageEach{coin: true}`** (one flip per target, the damage on heads): mep-71 / me3-47 Mega Zygarde ex Nullifying Zero.
- sv10-106 Super Sandstorm (`DamageEach side Both where Bench {damaged}`).
- Own Bench only: me55-82 / zsv10pt5-53 / sv6-98 Earthquake / Break Ground.
- sv7-61 Drifblim (`DamageEach side Own where Any {name_has:"Drif"}`).
- zsv10pt5-28 Blizzard Burst (**`DamageEach.amount_per_x`**: one hit of 10 × X, not X hits).

**F36 (+16)**
- **`SelfVulnerableNext{amount}`** (the attacker takes +N next turn): me5-58 Mabosstiff Plunging Headbutt.
- `DefenderVulnerable`: me55-110, sv8-105 Screech.
- `BoostNext`:
  - sv9-129 Komala, me4-45 No Reprieve, sv6-76 Kilowattrel;
  - rsv10pt5-73 Watchog Focus Energy (**`BoostNext{set_base: 240, attack: "Hyper Fang"}`**).
- **`Shield{max_damage: n}`** ("prevent damage of N or less"): rsv10pt5-46, sv9-2 Harden.
- **`ReduceDamageNext{attacker: filter}`**: me5-64 Bronzong Metal Block (`{evolution:true}`).
- **`PassiveReduce{attacker: filter}`**: me2-22 Dewgong (`{types:["Fire","Water"]}`).
- zsv10pt5-23 Carracosta: `PassiveImmune` + `PassivePreventEffects{attacker:{has_card:{kind:SpecialEnergy}}}` through `pmatch_attacker`.
- `PassiveWeakenOpp`:
  - me4-57 Garbodor (`attacker: {has_card:{kind:Tool}}`);
  - me55-28 Pikachu Lonely Gaze (all my Pokémon, before W/R).
- `PassiveTypes`: me2pt5-117 Carbink, sv8-37 Scovillain ex.

**F37 (+10)**
- **`HealSelf{from_damage: true}`**: heal the damage this attack dealt to the opponent's Active (AttackCtx `dealt_active`, set by
  `deal_attack_damage`). Cards: sv6pt5-9 Iron Moth Suction, sv8-25 / sv9-4 Leech Life, sv6-13 / rsv10pt5-10 Giga Drain.
- **Cond `KoByThisAttack`**: AttackCtx `ko_hit` is set when a hit leaves the target at damage ≥ HP. It is read in pass 1:
  `[SkipUnless KoByThisAttack, Shield{damage}]`. Cards: me1-80 Shadowy Side Kick, me4-26 Golisopod Critical Slash.
- `OnDamaged.watch {name_has:"Wishiwashi"}`: me55-22 Wishiwashi.
- Tool `on_damaged{ko_only}`: Amulet of Hope.
- **Cond `WeakToAttacker`** (the holder's Weakness = the attacker's type): Adversity Policy.

**F38 (+3)**
- **Trigger `OnCheckup`** (runs in Checkup after the conditions): me55-119 Snorlax `[Require SelfMatch{status:["Asleep"]}, HealFull]`.
- **`Status{Confused, counters: 8}`** (Player `conf_n`): sv7-49 Lanturn.
- **`StatusChoose{options:[…]}`** (the attacker's `PickOpt`): me1-92 Grafaiai Miraculous Paint.

### P3 additions (16)

**F42 (+14)**
- `DefenderLock{attack}` (all attacks): sv9-140 Aromatic Stomps (after `Flip` / `SkipUnless Heads`), sv8-140 Appletun Melting
  Sweetness, zsv10pt5-26 Sheer Cold, zsv10pt5-25 Cubchoo Snotted Up, sv5-46 Freezing Chill.
- `DefenderLock{smokescreen}`: me3-39 / me1-69 / sv6-92 Sand Attack, and me4-17 Octillery Jet of Ink (**`smokescreen_coins: 2`**:
  both coins must be heads).
- **`DefenderLock{end_turn_on_attach}`** (their turn ends if they attach Energy from hand to it): sv6pt5-17 Hypno Daydream.
- `DefenderLock{attach_from_hand}`: me4-39 Trevenant Cursed Roots.
- `SelfNoRetreatNext`: sv10-141 Skarmory Roost.
- **`RetreatLockNext{side: Opp, filter: {status:["Poisoned"]}}`** (player-level; the filter is read live): Roxie's Performance.
- **Stadium `KeepConfusion`** (evolving / devolving does not remove Confusion; checked in `evolve_slot` / Devolve): Dizzying Valley.

**F43 (+1)**: **trigger `SelfToActive`** (this Pokémon moves from the Bench to the Active Spot during my turn): sv10-3 Yanmega ex
Buzzing Boost. Today it is "usable any time during the turn it moved up". It also needs F51 for Jet Cyclone.

**F47 (+1)**: Technical Machine: Fluorite (Tool attacks + `end_turn: [DiscardSource]`; F37's `DiscardSource` also works in Tool
`end_turn` lists).

### P4 additions (29)

**F33 (+10)**
- `OppHandRandom`: me2-78 Aipom (`dest: Deck`), dlr-68 / rsv10pt5-56 / me2pt5-134 / sv7-83 Knock Off, me3-14 Talonflame,
  sv5-22 Scovillain ex, me4-41 Ghostly Touch, sv5-43 Chew Off.
- me1-66 Houndstone Horrifying Bite (**`OppHandRandom{per_x}`** after `CoinCount{until_tails}`).

**F39 (+4)**
- **`ShuffleOppBench{where: "Any"}`** (the Active may be picked; the opponent then promotes): me1-15 Shiftry Reversing Gust.
  The arm is in P2's `attack_pass1` region, so P4 adds only the field and the `slot_ok` arm under its own anchor.
- **`ToHand{target: "Choose", where: "Bench"}` in attacks**: rsv10pt5-37 Swoobat Happy Return.
- `KnockOut{where: Choose, side: Opp}` including the Bench: me2pt5-78 TR Exeggutor Tri Kinesis.
- **`PassiveKoTo{cards: {kind: BasicEnergy, type: Water}, ko: {type: Water}, dest: Hand}`** (the attached cards of my KO'd
  Pokémon go to hand): sv10-55 Huntail.

**F40 (+1)**: **Stadium `StadiumPrize{delta: -1, ko: {type: Colorless}, by_attack: true}`** (same `process_kos` step as
`PassivePrize`): Legendary Summit.

**F46 (+6)**
- `ByOpp` + `Search{from: Hand, n: 3, min: 3, dest: Deck}`: me2pt5-91 Banette Cursed Words.
- **`Search{dest: Bench, any_stage: true}`**: sv8-158 Maushold Familial March.
- **`Search{dest: "Reveal"}`** (the cards stay in hand, revealed; `distinct_types`, X = picks): dlr-83 Kecleon Colorful Whip.
- Search to Bench **sets Sel** (the benched Pokémon), so a later `MoveEnergy{to: Sel}` works: sv6-46 Jynx Inviting Kiss.
- **`Search.per_x`** (n = X): me1-99 Gholdengo All-You-Can-Grab, me3-63 Gormandizer.

**F49 (+8)**
- `RevealOppHand`: zsv10pt5-71 Scout, me55-26 Peer At, sv6-66 Curiosity, sv6pt5-16 Eerie Gaze.
- `PeekOppTop{look: 1}` + `Optional{n: 1}` + **`OppShuffleDeck`**: sv6pt5-33 Inkay.
- `Rest::Keep` (the cards not taken stay on top): rsv10pt5-16 Litwick Brighten and Burn, sv9-84 Rockruff Dig It Up.
- Deduction Kit (the mode `PickOpt` comes **after** the look: `Search{from: Top, look: 3}` window, then reorder vs `rest: ShuffleBottom`).

### P5 additions (13)

- **F45 (+7)**
  - `Heal{target: Choose, where: Bench, filter}`: me55-12 Ho-Oh Sacred Breath (`full`), me55-77 Comfey, mep-26 Meloetta (`{type: Psychic}`).
  - `HealAll{filter: {type: Lightning}}`: Clemont's Quick Wit.
  - `HealAll{side: Both}`: Grisham.
  - **Stadium `HealMult{factor: 2}`** (in `heal()`; P3 also edits `heal()` for the heal lock, a two-line overlap): Legendary Trench.
  - "If you healed any damage" = `SkipUnless XGe 1` after Heal / HealAll (X = Pokémon healed): sv8pt5-8 Whimsicott.
- **F50 (+4)**: `DiscardTools{who: OppActive, all}` + `BeforeDamage`: me3-61 Raticate, me1-102 Spearow Pluck, me55-107
  Zamazenta Fend Off, sv6-45 Seaking Peck Off.
- **F51 (+1)**: `MoveEnergy{one_target, all: true}`: sv8-20 Castform Sunny Assist.
- **F52 (+1)**: `PassivePreventEffects{from: ["Items","Supporters"]}`: sv6pt5-45 Fraxure.

### Not planned / already exact

- **Tyme** (the opponent guesses a hidden HP value): a hidden-information mini-game with an opponent decision over private
  information. It stays `todo`. It is excluded from the deck builder, and it is not stronger than printed.
- **Same result already:** Caretaker, Tate & Liza's Training.
- **Fine as encoded:**
  - Celebratory Fanfare: the turn ends with no heal, a pointless case;
  - Paradise Resort: Retreat set to 0, correct for the current pool;
  - me3-17: the Energy discard target.
- **Data only:**
  - dlr-79 Delibird: `rest: ShuffleBottom` exists; it failed only on the stale snapshot (F55 tooling);
  - the `new8` / `new10` overrides of older batch entries are resolved by the F55 merge-precedence rule.

---------------------------------------------------------------------------------------------------

## Package boundaries (P1–P5)

P0 put **one anchor line per package** (`// ---- R5 P1 ----` … `// ---- R5 P5 ----`, in `build_pool.py`
`# ---- R5 Pn ----`) into every enum, struct, initializer and match the packages extend. **Insert only directly
below your own anchor line**; never edit another package's anchor or the lines between anchors. Two packages
inserting under adjacent anchor lines merge cleanly (checked with git). Where a whole function belongs to one
package, the function body starts with that package's anchor; edit the rest of that function freely (it is yours).

**Shared anchors (every package has one in each):**
- `cards.rs`: `enum Effect` (end, with a one-line scope note per package), `enum Cond`, `enum Count`,
  `enum Trigger`, `enum Target`, `RawFilter` + `XFilter` + `From<RawFilter>` (new filter fields: all three),
  `Effect::is_scaler_r5` / `sets_x_r5` (`matches!` arms), `infer_target`, `struct Feat` and the flag block after
  the `Feat { .. }` literal in `Pool::from_json` (`feat.x = …;` lines), `struct Pool`, `CardDef` / `RawCard` and
  the `CardDef { .. }` literal, `AttackDef` / `RawAttack` and the `AttackDef { .. }` literal, `AbilityDef` /
  `RawAbility` and the `AbilityDef { .. }` literal.
- `state.rs`: `Slot` + `Slot::EMPTY` + `Slot::clear_attack_effects`, `Player` + `Player::new`, `Game` (+ the
  `Game { .. }` literal in `engine.rs` `Game::new`), `AttackCtx` + `AttackCtx::NONE`, `enum Purpose`.
- `engine.rs` matches: `apply_effect` (before `_ => {}`), `attack_pass0` (new scalers, before `_ => {}`),
  `attack_pass1` (before `ref e =>`), `slot_ok`, `pick_slot`, `pick_opt` (each before its `_ =>` arm), `cond`
  (after the P0 arm), `count`.
- `bots.rs` `hint_choice` (start; one anchor per package).
- `tools/build_pool.py`: after `ATTACK_KEYS` (add the override keys you introduce to `ENGINE_KEYS` /
  `ABILITY_KEYS` / `ATTACK_KEYS` / `POKEMON_KEYS`; the strict build rejects unknown keys).
- `EFFECTS.md` "Round 5 additions": your `### Pn` heading. `tests/features.rs`: append a `// === R5 Pn` section
  at the end of the file (P0's section is `r5p0_*`, pool `SYN5`; use your own pool constant `SYN5_Pn`).

**P1 (counts, conditions, filters; F31, F32, F57a)**
- `engine.rs`: `Game::xmatch_fields` (body; P0 has `unreachable!`), `Game::count` (arms below the P1 anchor; drop
  the `_ => unreachable!` once every kind is done), `cond` arm `Cmp | SelfMatch | OppActiveMatch` (replace the P0
  `unreachable!` arm), `attack_cost_of` (CostLess `per: Count`, `n >= 99` last, GAP-A `PassiveOppCost`),
  `next_turn` (P1 anchor: `prize_mark`).
- `cards.rs`: remove the three `PENDING` guards (`From<RawFilter>`, `count_from_value`, `de_count_cond` /
  `de_filter_cond` → plain fields), `CostPer` / `CostLess.per`, `CoinCount`, `PerX.per: i16`, `MillOpp.per_x`,
  `PassiveHp.per`, attack `cost_if`, new ops under the P1 anchor; `Pool.feat.counts` (feat block).
- `bots.rs`: `max_x`, `attack_estimate` (P1 anchors). `state.rs` / `lib.rs`: the F57a API consts and `Phase::index`,
  `Action::parts` (new `impl` blocks at the end of `state.rs`).
- Every converted filter site already calls `pmatch` / `pmatch_r` / `pmatch_sl` (slot context), `cmatch` /
  `cmatch_r` (zone cards) or `pmatch_attacker(_r)` (the attacker): P1 needs no edit at those sites.

**P2 (damage pipeline, counters, Checkup; F34–F38, F53, P2-bugs)**
- `engine.rs` whole functions (P2 anchor at the top): `deal_attack_damage`, `hit`, `main_damage`, `checkup`,
  `resolve_pend`; plus `attack_damage`, `multi_damage`, `hp`, `weakness_of`, `bench_shield`, `dmg_shielded`,
  `counters_ok` (no anchor: P2 is the only package editing them; the P0 `attached_fx` / `pmatch_*` calls in them
  stay), the damage / counter arms of `attack_pass1` / `slot_ok` / `pick_slot`.
- `bots.rs`: `best_attack_damage`, `attack_estimate` (P2 anchor), `hint_best_target`, `hint_distribute`.
- `PassiveBoost.per` (parsed by P0) is multiplied in `attack_damage`. Energy-sourced `ToolReduce` /
  `ToolSurvive` `discard_after` currently discards nothing (`attached_fx` gives the source card): extend if needed.

**P3 (turn structure, triggers, locks; F42–F44, F47)**
- `engine.rs` whole functions (P3 anchor at the top): `begin_turn`, `end_of_turn`, `next_turn` (P3 anchor below
  P1's), `retreat`, `swap_active`, `trigger`, `may_attack`, `play_trainer`, `heal` (P3 anchor above P5's),
  `legal_attacks`; plus `retreat_cost_of`, `retreat_cost`, `attack_of`, the `step` tail (trigger queue), the
  `legal` Setup branch.
- `legal_main`: only the four `// ---- R5 P3 ----` points (evolve, attach, Supporter locks, retreat).
- `bots.rs` `score_move` (P3 anchor), trigger hints in `hint_choice`.

**P4 (removal, Prizes, hands, zones, hidden info; F33, F39, F40, F46, F49, F56, F57b, GAP-B)**
- `engine.rs` whole functions (P4 anchor at the top): `process_kos`, `remove_from_play`, `pick_card`, `close_pick`,
  `rest_of_look`, `determinize`, `update_info`; plus `open_pick`, `public_cards`, `run_effects` (`ByOpp`,
  `Optional.who/else`; P0 only added the `fx_self` line there).
- `bots.rs` `evaluate` (P4 anchor), new picks in `hint_choice`; `oppmodel.rs` `evidence` (P4 anchor).
- `AbilityDef.no_stack` goes in the AbilityDef / RawAbility P4 anchors.

**P5 (attached cards, Trainers, fossils, small ops; F45, F48, F50–F52, F54)**
- `engine.rs`: `trainer_playable` and `basic_playable` (P0 stubs returning true; already called once from
  `legal_main`), `attach_energy`, `energy_discarded` (P5 anchor at the top), `heal` (P5 anchor), `de_unit`,
  `status_immune`, `ability_off` (Bench scope), `fx_blocked` (the P5 comment line: drop the `fx::PK` mask for
  Item / Supporter kinds; also in `fx_ok` / `counters_ok`), Heal / HealAll / DiscardTools / Attach arms of
  `apply_effect`.
- `cards.rs`: `CardDef.play_as / twin_of` (CardDef P5 anchors), Attach / MoveEnergy / DiscardTools / Heal fields.
- `bots.rs`: `hint_accel_target`, `score_move` (P5 anchor: fossil play).

## Implementation notes (P0)

**Contents.**
- **F30 a** gust in attacks: `attack_pass1` arm `Gust | CoinGust | GustAndSwitch => open_slot(p, sides 2, bench)`
  (same as `run_effects`; `slot_ok` step 0 already applies effect prevention, so a Mist Energy holder isn't offered;
  a single legal target auto-settles). `BeforeDamage{n}`: the loader sets the `pass0` bits of the marker and the
  next n effects; `attack_pass1` treats the marker as a no-op. Sv6-127 / sv10-110 / sv10-91 / zsv10pt5-27 now work
  as encoded (they were counted exact but the gust did nothing).
- **F30 b** `AttackDef.pass0`, `AttackCtx.on`: u64; `is_pass0` / `atk_is_on` no longer have an "always on past 32"
  rule; an attack with more than 64 effects is a load error. AttackCtx grows by 4 B.
- **F30 c** `feasible`: `SelfEnergyToHand` / `DiscardSelfEnergy` with `n >= 99` need 1 Energy; `DiscardEnergy`
  with `n >= 99` behaves like `all`.
- **F30 d** `AbilityDef.trigger2`, JSON `"triggers"` (1–2 distinct; both `trigger` and `triggers` is an error);
  every `trigger ==` became `has_trigger`. `optional` defaults to true if either trigger is OnBench / OnEvolve.
  New: `resolve_pend` honours `optional` for an `OnDamaged` ability (the owner gets a `RunYesNo`; before, an
  OnDamaged ability always ran — no existing card has `optional` on an OnDamaged ability, so no behaviour change).
- **F41** `Game::attached_fx(pool, q, sl)` → (source card, effect) iterator (`AttachedFx`, no heap): the Tool's
  effects (unless NoTools) then each attached Energy card with non-empty `effects` (only when
  `feat.energy_effects`), each gated by its `holder` (through `pmatch`). `attached_effects` drops the source.
  It replaces `tool_effects` in `hp`, `retreat_cost` (now takes `q`), `retreat_cost_of`, `attack_cost_of`,
  `attack_damage` (ToolDamage / ToolReduce), `deal_attack_damage` (ToolSurvive); `bots::tool_mods` reads the Energy
  part too. `discard_after` only discards when the source is the Tool.
- **F55** `deny_unknown_fields` on `Effect`, `Cond`, `Count`, `RawFilter`, `AttachTo`, `PrizeReduce` (Raw card /
  attack / ability / filter structs already had it; serde 1.0.229 supports it on internally tagged enums). On a
  parse error `Pool::from_json` re-parses card by card (`locate_error`, only on failure: no cost when loading
  succeeds) and reports card, attack / ability, op / cond / count tag and the serde message. A thread-local
  `PENDING` list turns declared-but-unimplemented language parts into load errors (no runtime `unreachable!` can
  be reached from data). `build_pool.py`: strict override keys (`--lax` to warn and drop), `"triggers"` passed
  through, override warnings per (later file, earlier file) listing the keys whose content differs. `--only`
  group limiting, natural order and the `energy_new*` merge were already in place.
- **Interface stubs.** `SRef` / `XFilter` (all F31 fields, parsed from the same JSON object as the card fields via
  `#[serde(from = "RawFilter")]`; `CardFilter.x: SRef`, +2 B; `Pool.xfilters`), `enum Count` (all F32 kinds incl.
  §10 `PrizesTakenLastTurn`, `Sum{of: CRef}` with `Pool.count_lists`; a bare number = `Const`; fields read
  through `de_count` / `de_count_opt`), `CSide`, `CWhere`, `CmpOp`, `Cond::{Cmp, SelfMatch, OppActiveMatch}`,
  `PassiveBoost.per: Option<Count>`, `fx::{ITEM, SUPPORTER, TOOL, STADIUM, ENERGY, PK}`, `Game::fx_kind(pool, er)`
  (gates mask with `fx::PK`, so Trainer kinds are never blocked, as before), `Game.fx_self` (set per effect in
  `run_effects` = the list's target, per effect in `attack_run` = the attacker's slot by uid), `Game::count`
  (Const / X), `Feat` flags of §8 (`xfilter`, `energy_effects` computed; the rest false until their package).
  Engine's private `struct Count` (a `Sink`) was renamed `CountSink`.
- **Filter conversion.** Every `.matches(` / `pool.fmatch(` call in `engine.rs` now goes through
  `pmatch(pool, f, q, s)` / `pmatch_r` (slot known), `pmatch_sl` / `pmatch_r_sl` (a `&Slot`: index found by
  address, else uid — only evaluated when the filter has an `x` part), `cmatch` / `cmatch_r` (zone / attached
  cards: hand, deck, discard, Prizes, Stadium, energy cards, KO'd cards, last attacker, cards being evolved into),
  `pmatch_attacker(_r)(pool, f, by, src)` (the attacker: slot by `atk.uid`, else `by`'s Active if `src` is on top,
  else card-only), `holder_at` (Tool / Energy `holder`). `stadium_no_ability` now takes (q, s). Left card-only on
  purpose: the free functions `holder_ok`, `energy_units` (no `Game`; bots' estimates) and the bots' zone filters.
  With no `x` part `xmatch` is one compare, so behaviour is identical (all R1–R4 tests and the heuristic fixture
  pass unchanged).
- **Data (PRIORITY_PLAN (a) + F30 d + F41):** sv5-126 Hoothoot (`Search{OppHand, n 0}`), me1-105 Delibird and
  sv6-9 Volbeat (`FirstTurnAttack`), Grimsley's Move (`rest: ShuffleBottom`, `min` dropped), sv10-3 Yanmega ex
  (new4 entry made identical to new10; it was already exact), mep-16 / me2-53 Flygon (`triggers`, `active_only`,
  `ko_only`), Voltaic Lightning Energy (energy_new1 + energy_new7). Coverage: exact 1845 → 1852, approx 418 → 411;
  tournament cards exact 455 → 456; tournament decks fully exact 1307 → 1308 (of 1308).
- **Strict loading found no typos** in the current card files (real pool, every override entry in
  `data/effects/**` loaded as synthetic cards, and `data/cards.json`).
- **Tests** (`tests/features.rs`, `r5p0_*`, pool `SYN5`): strict errors (card / op / field, pending parts, Count
  number, trigger + triggers), a 50-effect attack with a SkipUnless at index 44, the 65-effect load error, gust in
  an attack (Mist Energy holder skipped, Weakness on the new Active, 2-target pick, `BeforeDamage`), Optional "all",
  Flygon on evolve / on KO (yes and no), Voltaic (+20 Lightning holder, +0 Colorless, Bench untouched), `fx_kind`,
  real-pool checks. 103 + 5 tests pass in release and debug; `py/` (`cargo check`) builds.
- **Bench** (`ptcg bench --games 40000`, random 1 core, 3 runs): before 16738 / 17456 / 17163 (median 17163),
  after 17585 / 18857 / 18966 (median 18857) games/s; identical decision counts (143 / game). Heuristic 1 core
  median 9726 → 10112.
- **Not done in P0** (per brief): every later feature; `Count` kinds other than Const / X; XFilter evaluation;
  Trainer-kind effect prevention. `target/snap/ptcg.exe` was refreshed with the P0 binary.
