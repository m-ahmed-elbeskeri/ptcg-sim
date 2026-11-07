# Review: Trainers and Special Energy

**Scope:** `data/effects/trainers.json` (104 entries), `data/effects/trainers/extra.json` (41) and `data/effects/energy.json` (17), 162 cards in all.
**Checked against:** printed text in `data/standard_cards.json`, `EFFECTS.md`, and `src/cards.rs` / `src/engine.rs` (legal_main, trainer_targets, play_trainer, run_effects, apply_effect, pick rules, energy_units, attack_damage, end_of_turn, check_bench, can_evolve).

**Not in the pool.** Ten names are not in `standard_cards.json`, so `build_pool.py` never imports them and they have no effect in games today: Nest Ball, Professor's Research, Iono, Arven, Earthen Vessel, Super Rod, Counter Catcher, Penny, Reversal Energy and Double Turbo Energy. I reviewed them against their known printed text anyway.

## Summary

| | count |
|---|---|
| Cards reviewed | 162 |
| CORRECT | 136 |
| WRONG | 26 |
| of which STRONGER than printed | 17 (3 major: Iono, Salvatore, Glass Trumpet; 14 minor: can be played when they would do nothing) |
| of which an "approx" note is out of date (the Round 4 op now exists) | 5 (Area Zero Underdepths, Forest of Vitality, Strange Timepiece, Grand Tree, Penny) |
| other weaker or inexact | 4 (Precious Trolley, Morty's Conviction, Jumbo Ice Cream, Poké Vital A) |

---

## WRONG: stronger than printed (major)

### Iono (not in the pool)
- **What's wrong:** It is encoded as `OppHandBottomDraw n:0`. The opponent's whole hand goes to the bottom of their deck and they draw **0**. You keep your own hand and don't draw. The printed card says each player puts their hand on the bottom, then each player draws 1 card per Prize card they have left. This is far stronger than printed. If Iono is ever added to the pool, it would be a one-card hand-wipe.
- **Replacement:** No op exists yet for "draw 1 per own remaining Prize, both players". Until one does, make it a harmless no-op:
```json
"Iono": {"effects": [], "approx": "not implemented: needs HandToBottom both + a 'draw per own remaining Prize cards' op for each player"}
```

### Salvatore
- **What's wrong:** The approx version (`Search` any Evolution card into the hand) lets you take *any* Evolution Pokémon into your hand, including ones with Abilities, and play it later. That is a flexible tutor. The printed card finds a card with **no Abilities** that evolves from one of your Pokémon and puts it straight onto that Pokémon. It also works on your first turn and on Pokémon put into play this turn. `EvolveFromDeck` (F26) now does exactly this.
- **Replacement:**
```json
"Salvatore": {"effects": [{"op": "EvolveFromDeck", "target": "Choose", "n": 1, "filter": {"has_ability": false}, "ignore_turn": true}]}
```

### Glass Trumpet
- **What's wrong:** `AccelFromDiscard n:2` has no rule that the two recipients must be different (`recipient_ok` only checks bench and type), so both Energy can go to one Pokémon. The printed card says "Choose up to 2 of your Benched Colorless Pokémon and attach a Basic Energy … to **each** of them". It can also be played when there is no Benched Colorless Pokémon or no Basic Energy in the discard pile.
- **Replacement:**
```json
"Glass Trumpet": {"effects": [{"op": "Require", "cond": {"c": "HaveTera"}}, {"op": "Require", "cond": {"c": "BenchHas", "n": 1, "filter": {"type": "Colorless"}}}, {"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy"}}}, {"op": "Attach", "from": "Discard", "n": 2, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Bench", "filter": {"type": "Colorless"}}, "distinct_targets": true}]}
```

## WRONG: stronger than printed (minor): playable when it would do nothing

A Trainer whose target is `Target::None` is always legal unless a `Require` blocks it (`legal_main` → `requires_ok` → `trainer_targets`). A `Search` or `Attach` from the discard pile with nothing to pick still resolves, doing nothing. Under the real rules you can't play a card that picks from a known zone when it has no legal card. In the engine, these cards can be "played" to thin your hand for free. That matters for draw-until cards (Ariana, Surfer, Iris, Naveen) and for Gladion's Final Battle ("last card in hand"). Searching the hidden deck is fine and is not affected.

Each card below needs the `Require` lines added. The rest of each card is unchanged.

### Night Stretcher
```json
"Night Stretcher": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "PokemonOrBasicEnergy"}}}, {"op": "Search", "n": 1, "from": "Discard", "filter": {"kind": "PokemonOrBasicEnergy"}}]}
```
### Lana's Aid
```json
"Lana's Aid": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "PokemonOrBasicEnergy", "rule_box": false}}}, {"op": "Search", "n": 3, "from": "Discard", "filter": {"kind": "PokemonOrBasicEnergy", "rule_box": false}}]}
```
### Sacred Ash
```json
"Sacred Ash": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "Pokemon"}}}, {"op": "Search", "n": 5, "from": "Discard", "dest": "Deck", "filter": {"kind": "Pokemon"}}]}
```
### Miracle Headset
```json
"Miracle Headset": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "Supporter"}}}, {"op": "Search", "n": 2, "from": "Discard", "filter": {"kind": "Supporter"}}]}
```
### Energy Recycler
```json
"Energy Recycler": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy"}}}, {"op": "Search", "n": 5, "from": "Discard", "dest": "Deck", "filter": {"kind": "BasicEnergy"}}]}
```
### Tarragon
```json
"Tarragon": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "PokemonOrBasicEnergy", "type": "Fighting"}}}, {"op": "Search", "n": 4, "from": "Discard", "filter": {"kind": "PokemonOrBasicEnergy", "type": "Fighting"}}]}
```
### Max Rod
```json
"Max Rod": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "PokemonOrBasicEnergy"}}}, {"op": "Search", "n": 5, "from": "Discard", "filter": {"kind": "PokemonOrBasicEnergy"}}]}
```
### Energy Retrieval
```json
"Energy Retrieval": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy"}}}, {"op": "Search", "n": 2, "from": "Discard", "filter": {"kind": "BasicEnergy"}}]}
```
### Super Rod (not in the pool)
```json
"Super Rod": {"effects": [{"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "PokemonOrBasicEnergy"}}}, {"op": "Search", "n": 3, "from": "Discard", "dest": "Deck", "filter": {"kind": "PokemonOrBasicEnergy"}}]}
```
### Wondrous Patch
```json
"Wondrous Patch": {"effects": [{"op": "Require", "cond": {"c": "BenchHas", "n": 1, "filter": {"type": "Psychic"}}}, {"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy", "type": "Psychic"}}}, {"op": "AccelFromDiscard", "etype": "Psychic", "n": 1, "bench_only": true, "recipient": "Psychic"}]}
```
### N's PP Up
```json
"N's PP Up": {"effects": [{"op": "Require", "cond": {"c": "BenchHas", "n": 1, "filter": {"owner": "N"}}}, {"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy"}}}, {"op": "Attach", "from": "Discard", "n": 1, "filter": {"kind": "BasicEnergy"}, "to": {"where": "Bench", "filter": {"owner": "N"}}}]}
```
### Rosa's Encouragement
```json
"Rosa's Encouragement": {"effects": [{"op": "Require", "cond": {"c": "MorePrizesThanOpp"}}, {"op": "Require", "cond": {"c": "InPlayHas", "n": 1, "filter": {"stage": 2}}}, {"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy"}}}, {"op": "Attach", "from": "Discard", "n": 2, "filter": {"kind": "BasicEnergy"}, "to": {"filter": {"stage": 2}}, "one_target": true}]}
```
### Philippe
```json
"Philippe": {"effects": [{"op": "Require", "cond": {"c": "InPlayHas", "n": 1, "filter": {"type": "Metal"}}}, {"op": "Require", "cond": {"c": "DiscardHas", "n": 1, "filter": {"kind": "BasicEnergy", "type": "Metal"}}}, {"op": "Attach", "from": "Discard", "n": 2, "filter": {"kind": "BasicEnergy", "type": "Metal"}, "to": {"filter": {"type": "Metal"}}, "one_target": true}]}
```
### Tool Scrapper
- **What's wrong:** It can be played with no Tool in play. No condition exists for "any Pokémon Tool attached to any Pokémon, either side". It needs a new cond, for example `ToolInPlay{sides}`. Until then, add a note:
```json
"Tool Scrapper": {"effects": [{"op": "DiscardTools", "n": 2, "upto": true, "sides": "Both"}], "approx": "playable with no Pokémon Tool in play (needs a ToolInPlay cond)"}
```

## WRONG: out-of-date "approx" (the Round 4 op now exists in cards.rs / engine.rs)

### Area Zero Underdepths
`BenchSize` (F27) exists. `bench_max` evaluates the cond for each player. `check_bench` makes a player discard down to 5 when the cond stops holding or the Stadium leaves play, and `bench_first` makes the player who played the Stadium discard first.
```json
"Area Zero Underdepths": {"effects": [{"op": "BenchSize", "n": 8, "cond": {"c": "HaveTera"}}]}
```

### Forest of Vitality
`EvolveAnytime` exists. `can_evolve` already excludes the player's first turn.
```json
"Forest of Vitality": {"effects": [{"op": "EvolveAnytime", "filter": {"type": "Grass"}, "into": {"type": "Grass"}}]}
```

### Strange Timepiece
`Devolve` exists. `devolve()` sets `no_evolve_turn` ("can't evolve this turn"). The trainer target `OwnEvolved` does not check the filter, so `target_filter` is needed as well.
```json
"Strange Timepiece": {"target_filter": {"type": "Psychic"}, "effects": [{"op": "Devolve", "side": "Me", "target": "Target", "filter": {"type": "Psychic"}, "any_number": true, "dest": "Hand"}]}
```

### Grand Tree
`EvolveFromDeck` exists. The Stage 1 step keeps the normal timing rules, so it can't evolve during your first turn or a Basic put into play this turn. The Stage 2 step needs `ignore_turn`, because `evolve_slot` sets `entered = turn` on the Stage 1. It only runs if the first step evolved something (X).
```json
"Grand Tree": {"effects": [], "action": [{"op": "EvolveFromDeck", "target": "Choose", "n": 1, "filter": {"stage": 1}, "pokemon": {"stage": 0}}, {"op": "SkipUnless", "cond": {"c": "XGe", "n": 1}, "n": 1}, {"op": "EvolveFromDeck", "target": "Sel", "filter": {"stage": 2}, "ignore_turn": true}]}
```

### Penny (not in the pool)
`ToHand` exists. Its target is `OwnPokemon`, which already requires a second Pokémon in play. The printed card says "Put 1 of your Basic Pokémon and all attached cards into your hand."
```json
"Penny": {"target_filter": {"stage": 0}, "effects": [{"op": "ToHand"}]}
```

## WRONG: weaker or inexact

### Precious Trolley
"Any number of Basic Pokémon" is capped at 5. That caps the card wrongly once Area Zero Underdepths gives 8 Bench slots. `bench_room` already stops overfilling.
```json
"Precious Trolley": {"effects": [{"op": "Search", "n": 8, "dest": "Bench", "filter": {"stage": 0}}]}
```

### Morty's Conviction
"Draw a card for each of your opponent's Benched Pokémon" is capped at 5 draws, so it is wrong when the opponent has an 8-slot Bench (Area Zero).
```json
"Morty's Conviction": {"discard": 1, "effects": [{"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 1}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 2}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 3}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 4}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 5}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 6}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 7}, "n": 1}, {"op": "Draw", "n": 1}, {"op": "SkipUnless", "cond": {"c": "OppBenchGe", "n": 8}, "n": 1}, {"op": "Draw", "n": 1}]}
```

### Jumbo Ice Cream
`target_min_energy` counts attached Energy **cards** (`n_energy`). The printed "3 or more Energy attached" counts Energy, so a Team Rocket's Energy counts as 2. `ActiveEnergyGe` reads `etotal` (units).
```json
"Jumbo Ice Cream": {"target_where": "Active", "effects": [{"op": "Require", "cond": {"c": "ActiveEnergyGe", "n": 3}}, {"op": "Heal", "amount": 80}]}
```

### Poké Vital A
"This card can't be put into your hand or deck from the discard pile" is not encoded. Today this is harmless: no encoded effect returns Items or Trainers from the discard pile. It needs a note so the gap isn't forgotten.
```json
"Poké Vital A": {"effects": [{"op": "Heal", "amount": 150}], "approx": "'can't be put into your hand or deck from the discard pile' not enforced (no current effect recovers Items from the discard)"}
```

---

## CORRECT (136)

**trainers.json:** Boss's Orders, Ultra Ball, Lillie's Determination, Poké Pad, Buddy-Buddy Poffin, Unfair Stamp, Crispin, Judge, Special Red Card, Risky Ruins, Crushing Hammer, Dawn, Rare Candy, Team Rocket's Watchtower, Ciphermaniac's Codebreaking, Cyrano, Energy Switch, Hilda, Secret Box, Air Balloon, Switch, Team Rocket's Petrel, Bug Catching Set, Pokégear 3.0, Jamming Tower, Xerosic's Machinations, Black Belt's Training, Prime Catcher, Hero's Cape, Brave Bangle, Handheld Fan, Brock's Scouting, Festival Grounds, Briar, Team Rocket's Factory, Lucky Helmet, Battle Cage, Kieran, N's Castle, Enhanced Hammer, Team Rocket's Transceiver, Team Rocket's Ariana, Team Rocket's Giovanni, Team Rocket's Proton, Gravity Mountain, Fighting Gong, Gladion's Final Battle, Team Rocket's Archer, Pokémon Center Lady, Surfer, Janine's Secret Art, Premium Power Pro, Colress's Tenacity, Roto-Stick, Carmine, Tera Orb, Energy Search, Dusk Ball, Maximum Belt, Punk Helmet, Cynthia's Power Weight, Explorer's Guidance, Super Potion, Hassel, Pokémon Catcher, Lively Stadium, Larry's Skill, Harlequin, Naveen, Rust Syndicate Grunt, Lacey, Ethan's Adventure, Drayton, Mega Signal, Lumiose Galette, Cook, Hop's Bag, Potion, and (not in the pool) Nest Ball, Professor's Research, Arven, Earthen Vessel, Counter Catcher.

**extra.json:** Eri, Binding Mochi, Academy at Night, Gwynn, Lillie's Pearl, Wally's Compassion, Prism Tower, Lumiose City, Nighttime Mine, Bianca's Devotion, Transformation Tome, Acerola's Mischief, Powerglass, Lisia's Appeal, Hand Trimmer, Lucian, Sparkling Crystal, Community Center, Ruffian, Counter Gain, Scoop Up Cyclone, N's Plan, Survival Brace, Sacred Charm, Spikemuth Gym, Hop's Choice Band, Postwick, Redeemable Ticket, Mystery Garden, Payapa Berry, Iris's Fighting Spirit, Light Ball, Team Rocket's Venture Bomb, Iron Defender, Surfing Beach, Gravity Gemstone.

**energy.json:** Telepathic Psychic Energy, Enriching Energy, Mist Energy, Growing Grass Energy, Prism Energy, Boomerang Energy, Spiky Energy, Team Rocket's Energy, Ignition Energy, Legacy Energy, Rocky Fighting Energy, Luminous Energy, Neo Upper Energy, Jet Energy, Bubbly Water Energy, and (not in the pool) Reversal Energy, Double Turbo Energy.

## Engine notes (not card-file errors; for whoever owns engine.rs)

- `on_attach` (Enriching, Telepathic Psychic, Jet) only fires on the manual once-per-turn `Action::Attach`. Under the rules, attaching "from your hand" by an Ability (for example `AttachFromHand`) also triggers "When you attach this card from your hand". This is weaker than printed in those cases.
- `target_min_energy` counts cards, not Energy units. Jumbo Ice Cream is the only user, and it is fixed above with a `Require`.
- N's Plan can be played with no Energy on the Bench. There is no cond for "my Benched Pokémon have Energy". This is minor (it is a Supporter), so I left it as CORRECT.
- Effect variants are not `deny_unknown_fields`, so a misspelled field in an op is silently ignored. I checked by hand that every field used in these three files exists on its op.
