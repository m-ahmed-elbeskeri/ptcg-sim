# Meta check follow-up: Crustle, Slowking and Rocket's Honchkrow

This follows up on `report.md` (checkpoint update 1120). The bot rated three archetypes far from their real
results: Crustle 81% against the field, Slowking 16% and Rocket's Honchkrow 15%. For each one I asked: is the
cause an **engine rules bug** or a **pilot weakness**?

**Verdict: all three are pilot weaknesses. I found no rules bug.**

- 18 new engine tests (`tests/meta_rules.rs`) play the real cards through `Game::step`, and all of them pass with
  the engine unchanged.
- The engine's code did not change, so `equiv_check` and the leak check do not apply.
- The full `cargo test --release` suite passes.

## Method

- **Rules.**
  - I read the printed text of every key card in the 9 lists the meta check used, plus Dragapult 583/01 and
    Dragapult Dusknoir 549/01.
  - `data/coverage.json` marks every one of these cards `exact`. The `approx_notes` in
    `data/effects/todo/approx_all.json` are stale for these cards, and the effect data has superseded them.
  - I then tested the interactions that decide these matchups on the real card pool.
- **Game logs.**
  - `py/python/deckbuild/watch_games.py` plays net-vs-net games (same Gumbel sampling as `arena.py`) and logs
    every decision. For each decision it records the turn, the seat, the Prizes left, the chosen action and the
    attacks on offer.
  - I logged 40 games per matchup, alternating seats. The logs are in `pilot_logs/*.jsonl.gz`.
- **Pilot-independent checks.**
  - Rust `arena` with heuristic and greedy(2) pilots on both seats, 800 games per matchup.
  - The ISMCTS search pilot (`search:CKPT,mode=is,sims=32,leaves=4`), 96 paired games.

## Win rates (deck A vs Dragapult 583/01 unless noted; A's win %)

| Matchup | net (report, 576 g) | net (96 g) | search (96 g) | heuristic (800 g) | greedy(2) (800 g) |
|---|---|---|---|---|---|
| Crustle 559/02 vs Dragapult | 86 | 85 | 83 | 67 | 62 |
| Crustle 559/02 vs Dragapult Dusknoir 549/01 | 87 | 80 | 85 | 79 | 74 |
| Slowking 584/01 vs Dragapult | 11 | 3 | 5 | 24 | 22 |
| Rocket's Honchkrow 584/02 vs Dragapult | 4-5 | 2 | 5 | 11 | 38 |

Every pilot shows the same direction of skew, but this is not independent confirmation that the matchups really
are this lopsided. None of these pilots plans beyond one turn:

- **Heuristic** attacks with whatever is Active, and it scores Crustle's shield as 0 damage.
- **Greedy** is a one-ply determinised lookahead.
- **Search** uses the net's priors with only 32 simulations, so it inherits the net's blind spots: it moves none
  of the four matchups.

So all four share the same blind spot: lines that need set-up over several turns. These are the routes around
Crustle, and Slowking's and Honchkrow's engines. Where a better pilot can matter, it moves the needle: greedy lifts
Honchkrow from 2-11% to 38%.

---

## 1. Crustle (anti-ex wall)

### Rules verified

| Card | Printed text (key part) | Test |
|---|---|---|
| Crustle sv10-12 | *Mysterious Rock Inn:* "Prevent all damage done to this Pokémon by attacks from your opponent's Pokémon ex." | see the tests below |
| Mist Energy sv5-161 | "Prevent all effects of attacks used by your opponent's Pokémon done to the Pokémon this card is attached to. (... Damage is not an effect.)" | see the tests below |
| Spiky Energy sv9-159 | 2 counters on the Attacking Pokémon when the Active holder "is damaged" by an attack | see the tests below |
| Dwebble sv10-11 | *Ascension:* evolve from the deck | see the tests below |

What the tests establish:

- **Rock Inn prevents damage, not counters.**
  - Dragapult ex's Phantom Dive into an Active Crustle does 0 damage, but its 6 counters can go on a Benched
    Crustle (`crustle_phantom_dive_counters_land_on_bench_crustle`).
  - Placing damage counters is not damage, so this matches the official rules.
- **Only ex attackers, and only Crustle itself.**
  - Drakloak's Dragon Headbutt (not ex) does its 70.
  - Phantom Dive does its full 200 into an Active Mega Kangaskhan ex that has a Crustle on its Bench
    (`crustle_only_stops_ex_attackers_and_only_itself`).
- **Mist Energy stops attack effects.** Phantom Dive counters cannot be placed on a Mist-Energy Crustle
  (`crustle_mist_energy_blocks_phantom_dive_counters`), and neither can Mind Bend's Confusion.
- **Mist Energy does not protect the player.** Budew's Itchy Pollen still locks Items, because the lock targets the
  player, not the Pokémon (`crustle_mist_energy_vs_budew_and_confusion`).
- **Abilities go through.**
  - Munkidori's Adrena-Brain moves 3 counters onto a Mist-Energy Crustle.
  - Dusknoir's Cursed Blast puts 13 counters on it (`crustle_ability_counters_go_through`).
- **Spiky Energy needs damage.** It does not fire when the ex attack's damage is prevented, and it does fire
  against Drakloak (`crustle_spiky_energy_needs_damage`).
- **Ascension works** (`crustle_dwebble_ascension`).

### Pilot evidence

Dragapult side, 40 net games against Crustle (`pilot_logs/crustle_dragapult.jsonl.gz`):

- Crustle won **34 of 40**.
- **Dragapult took 1.1 Prizes per game on average.** In 19 of the 40 games it took none. Against Dragapult
  Dusknoir: 1.0 Prize per game, and 25 games with no Prize taken.
- **About 60% of Dragapult's attacks were ex attacks into the Active Crustle**, which deal 0 damage:
  - 62 of its 108 Dragapult ex attacks were Phantom Dive or Jet Headbutt into an Active Crustle (69 of 117 in the
    Dusknoir matchup).
  - Jet Headbutt was on offer in 774 decisions; it is useless here.
- **Non-ex attacks were rarely used.**
  - Drakloak's Dragon Headbutt: offered in 68 decisions, used 4 times.
  - Munkidori's Mind Bend: offered in 34, used 10.
  - Budew's Itchy Pollen (which locks Crustle's Crushing Hammer and Jumbo Ice Cream): 46 uses in 40 games.
- **Adrena-Brain was mostly wasted.** It was used 147 times, but 116 of those uses had no target pick. It was mostly
  activated with nothing to move.
- **Cursed Blast was rare.** In the Dusknoir games, Dusknoir used it 12 times and targeted Crustle 4 times.
- **Boss's Orders often had the wrong target.** Of 45 Boss's Orders, 7 targeted Crustle itself and 16 the
  Kangaskhan ex. Against Dragapult Dusknoir, 12 of 39 targeted Crustle.

**The competent line.** Against a Crustle wall, a strong player does three things:

1. Takes Prizes from the **Mega Kangaskhan ex** (2 Prizes each, unprotected), using Boss's Orders plus Phantom Dive.
2. Spreads Phantom Dive and Adrena-Brain counters onto Benched Dwebble and Crustle that have no Mist Energy.
3. Attacks the Active Crustle only with non-ex Pokémon (Munkidori, Drakloak, Dudunsparce), and keeps Budew's Item
   lock on.

The net does a little of each, but with no plan, and wastes most turns attacking a wall it cannot damage.

**Classification: pilot weakness, plus training exposure.** Crustle is about 3% of dealt decks, so the net has little
practice solving it.

---

## 2. Slowking

### Rules verified

- **Slowking sv7-58, Seek Inspiration:** "Discard the top card of your deck, and if that card is a Pokémon that
  doesn't have a Rule Box, choose 1 of its attacks and use it as this attack."
  - Kyurem's Trifrost is copied for P+C. It does 110 to two targets, discards Slowking's Energy, and Boomerang
    Energy comes back (`slowking_boomerang_energy_returns_after_copied_trifrost`).
  - Zeraora's Thunder Raid copy can target **only Benched Pokémon ex** (`slowking_thunder_raid_snipes_bench_ex`).
  - Milling a Rule-Box Pokémon does nothing (`slowking_seek_inspiration_whiffs_on_rule_box`).
- **Lillie's Clefairy ex, Fairy Zone:** opposing Dragon Pokémon become Weak to Psychic.
  - A copied Trifrost does **220 to an Active Dragapult ex**.
  - A Benched Dragapult ex cannot be hit at all, because of the Tera Bench protection.
- **Ciphermaniac's Codebreaking sv8pt5-104:** "Search your deck for 2 cards, shuffle your deck, then put those
  cards on top of it in any order." Either order is reachable (`slowking_codebreaking_any_order`, and the stacked
  Kyurem then fires in `slowking_codebreaking_then_trifrost_with_fairy_zone`).
- **Academy at Night:** either player may put a hand card on top of their deck once during their turn
  (`slowking_academy_at_night_top_deck`).

### Pilot evidence

Slowking side, 40 net games against Dragapult (9 won):

- **Seek Inspiration was never on offer**, in any decision of any game. The net never had a powered Slowking Active.
- Slowpoke was played in 13 of 40 games and evolved into Slowking in 6.
- **The net threw its own engine away.** It discarded Slowking 34 times and Slowpoke 35 times, mostly as Ultra Ball
  costs.
- It does play the engine's support pieces: Codebreaking 46 times, and Academy at Night 132 times. These were used
  without a Slowking to cash them in.
- The deck's damage came from Mega Kangaskhan ex (51 attacks) and Clefairy ex's Full Moon Rondo (17).

**The competent line:**

1. Bench 2 Slowpoke early.
2. Use Telepathic Psychic Energy and Wondrous Patch to power Slowking.
3. Use Academy at Night or Codebreaking to put Kyurem or Metagross on top.
4. Seek Inspiration, with Clefairy ex in play, for 220 or 300 into Dragapult ex.

The net never reaches step 3.

**Classification: pilot weakness.** The net has not learned the stack-then-attack engine.

---

## 3. Rocket's Honchkrow

### Rules verified

- **Team Rocket's Honchkrow me2pt5-127, Rocket Feathers:** "You may discard any number of Supporter cards that have
  'Team Rocket' in their name from your hand, and this attack does 60 damage for each card you discarded."
  - The pilot chooses how many: 0, 2, 4 and 6 give 0, 120, 240 and 360. There is no cap at 4.
  - Boss's Orders, which does not have "Team Rocket" in its name, is never offered.
  - Test: `honchkrow_rocket_feathers_any_number`.
- **Team Rocket's Mimikyu, Gemstone Mimicry:** "Choose 1 of your opponent's Active Tera Pokémon's attacks and use
  it as this attack." It copies Dragapult ex's Phantom Dive for P+C: 200 damage plus 6 counters on the Bench
  (`honchkrow_mimikyu_copies_phantom_dive`).
- **Team Rocket's Articuno, Repelling Veil:**
  - Phantom Dive counters cannot be placed on Basic Team Rocket's Pokémon.
  - The Stage 1 Honchkrow can still be targeted.
  - The Active Basic still takes the damage.
  - Test: `honchkrow_repelling_veil_vs_phantom_dive`.
- **Ignition Energy:** provides CCC on an Evolution and C on a Basic, and is discarded at the end of the turn
  (`honchkrow_ignition_energy`).

### Pilot evidence

Honchkrow side, 40 net games against Dragapult (5 won):

- **Rocket Feathers is badly sized.** Supporters discarded per use:
  - Into Dragapult ex: 0-6, often 1-2 (60-120 against 320 HP, so no Knock Out).
  - Into small targets: up to 6, for example 6 Supporters into a 110-HP Munkidori.
  - The Supporters are the deck's ammunition and its draw, so both kinds of mistake are costly.
- **The anti-Dragapult piece was almost unused.** Mimikyu was played in 21 games, but Gemstone Mimicry (copying
  Phantom Dive) was offered 29 times and used 3.
- **Turns were lost.** The net ended its turn 14 times with an attack legal. Murkrow's Deceit and Torment filled 25
  further attacks.

**Classification: pilot weakness.** The pilot cannot size a resource-spending attack or plan its Supporter hand
across turns. Greedy(2), a short lookahead that sizes the discard to the Knock Out, wins 38% against the net's 2-4%.

---

## Recommended remedies

1. **Deal these decks more often in training.** Raise Crustle, Slowking, Rocket's Honchkrow and Rocket's Mewtwo with
   `env.extra_decks` / `extra_repeat` to around 3-4x their current share. Deal them on both seats: the Crustle
   problem is "playing against X", while the Slowking and Honchkrow problems are "playing X".
2. **Add per-archetype league exploiters**, at least for Crustle (to teach the ex decks to route around the wall) and
   for Slowking and Honchkrow mains.
3. **Do not rely on the shallow search pilot for these decks.** Search at 32 simulations does not fix any of these three
   (83-85% / 5% / 5%): it inherits the net's priors. Until the net has been retrained, treat any non-standard
   archetype the net rates beyond 25/75 as unreliable, whichever pilot is used. Exclude Crustle-style walls and the
   two engine decks from the builder's fitness signal, or flag them.
4. **Re-run this check on each new checkpoint:**

   ```bash
   python -I py/python/deckbuild/watch_games.py --ckpt CKPT --a decks/real/559/02_Crustle.txt --b decks/real/583/01_Dragapult.txt --games 40 --out ...
   ```

   Then track these indicators:
   - Seek Inspiration uses per Slowking game (currently 0).
   - ex attacks into an Active Crustle (currently about 60% of Dragapult's attacks).
   - Gemstone Mimicry use rate (currently 3 of 29).
5. **Minor engine follow-up.** This is not a rules bug, but it is noise in the policy: Adrena-Brain can be activated
   with no damage counters to move, and the net does this about 3 times per game. It is worth checking whether the
   engine should offer an Ability whose effect cannot do anything.
