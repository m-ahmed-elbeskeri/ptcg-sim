# Deck builder report: smoke

- builder pilot: `py\python\train\runs\vast_next\latest.pt` (update 3754), raw policy both seats for search / final screening
- verification: off
- search: 4 generations, 5.8 min, 21,768 games, 160 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.015 x dead copies

## Best deck per type

One deck per type (the type of its main attacker), whatever its origin; win rate vs the real meta field from the final evaluation. Lists: `decks\built\smoke_newdecks\best_by_type/`.

| type | deck | origin | win vs field | 95% CI | verified (worst pilot) |
|---|---|---|---|---|---|
| Fire | Mega_Rayquaza (online-6aea6ad/00) | human seed | 64.0% | ±8.4 | - |
| Psychic | Alakazam / Dudunsparce | human | 63.8% | ±11.5 | - |
| Grass | Ogerpon_Meganium_Hydrapple (online-6aea3ff/00) | human seed | 51.9% | ±8.8 | - |
| Lightning | Talonflame ex / Mega Kangaskhan ex | human | 48.0% | ±11.5 | - |

<details><summary>Deck lists</summary>

**Fire: Mega_Rayquaza (online-6aea6ad/00)** (64.0%)

```
# Pokemon (16)
1 Bloodmoon Ursaluna ex
2 Ethan's Ho-Oh ex
1 Fezandipiti ex
1 Iron Thorns ex
2 Latias ex
3 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (29)
1 Adventure Lantern
2 Boss's Orders
2 Crispin
4 Cyrano
4 Energy Switch [me1-115]
1 Jamming Tower [sv6-153]
2 Judge
4 Legendary Pyroduct
2 Lillie's Determination
2 Switch
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
10 Basic Fire Energy
5 Basic Lightning Energy
```

**Psychic: Alakazam / Dudunsparce** (63.8%)

```
# Pokemon (20)
4 Abra [me1-54]
3 Alakazam [mep-3]
2 Dudunsparce
3 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Genesect [sv6pt5-40]
4 Kadabra [me1-55]
2 Lillie's Clefairy ex
# Trainer (31)
3 Battle Cage
2 Boss's Orders
3 Buddy-Buddy Poffin
4 Dawn
4 Hilda
4 Lillie's Pearl
4 Poké Pad
2 Rare Candy
1 Sacred Ash
1 Special Red Card
1 Strange Timepiece
1 Tate & Liza's Training
1 Wondrous Patch
# Energy (9)
2 Basic Psychic Energy [sv3pt5-207]
1 Enriching Energy
2 Mist Energy
4 Telepathic Psychic Energy
```

**Grass: Ogerpon_Meganium_Hydrapple (online-6aea3ff/00)** (51.9%)

```
# Pokemon (22)
2 Applin [sv6-17]
1 Bayleef [me2pt5-9]
1 Bayleef [me1-9]
1 Celebi [me1-12]
1 Chikorita [me2pt5-8]
1 Chikorita [me1-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
1 Hoothoot [sv7-114]
2 Hydrapple ex
2 Meganium [me1-10]
1 Meowth ex
1 Noctowl [sv8pt5-78]
1 Tapu Bulu
4 Teal Mask Ogerpon ex
# Trainer (25)
2 Boss's Orders
1 Briar
4 Bug Catching Set
1 Dawn
3 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (13)
13 Basic Grass Energy
```

**Lightning: Talonflame ex / Mega Kangaskhan ex** (48.0%)

```
# Pokemon (23)
1 Chien-Pao [sv8-56]
1 Fezandipiti ex
1 Iron Leaves ex
1 Koraidon ex [me2pt5-121]
2 Latias ex
2 Lillie's Clefairy ex
4 Mega Kangaskhan ex [me1-104]
2 Meowth ex
1 Raging Bolt ex
2 Talonflame ex
2 Teal Mask Ogerpon ex
1 Wellspring Mask Ogerpon ex
3 Zapdos [mep-98]
# Trainer (24)
2 Area Zero Underdepths
2 Boss's Orders
1 Ciphermaniac's Codebreaking
4 Crispin
2 Cyrano
3 Energy Switch [me1-115]
1 Glass Trumpet
2 Night Stretcher
1 Special Red Card
1 Switch
4 Ultra Ball
1 Unfair Stamp
# Energy (13)
2 Basic Fighting Energy
7 Basic Grass Energy
2 Basic Lightning Energy
1 Basic Psychic Energy [sv3pt5-207]
1 Basic Water Energy
```

</details>

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| elite: Hydrapple ex / Meganium | 0.0% | 18.7% | Hydrapple ex / Meganium |
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00) |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01) |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00) |
| elite: Talonflame ex / Mega Kangaskhan ex | 0.0% | 6.3% | Mega_Rayquaza (online-6aea6ad/00) |
| Slowking | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00) |
| Ogerpon_Meganium_Hydrapple | 3.9% | 4.2% | Ogerpon_Meganium_Hydrapple (online-6aea285/00); Ogerpon_Meganium_Hydrapple (online-6aea3ff/00) |
| Alakazam_Dudunsparce | 3.8% | 4.1% | Alakazam_Dudunsparce (online-6aea285/00); Alakazam_Dudunsparce (online-6ae901a/00) |
| Talonflame_Dusknoir | 3.2% | 3.4% | Talonflame_Dusknoir (online-6aea285/00); Talonflame_Dusknoir (online-6ae901a/00) |
| Dhelmise | 3.0% | 3.3% | Dhelmise (online-6aea285/00); Dhelmise (online-6ae901a/00) |
| N_s_Zoroark | 2.8% | 3.1% | N_s_Zoroark (online-6aea285/00); N_s_Zoroark (online-6ae901a/00) |
| Dragapult_Dudunsparce | 2.8% | 3.0% | Dragapult_Dudunsparce (online-6aea285/00); Dragapult_Dudunsparce (online-6ae901a/00) |
| Lopunny_Dudunsparce | 2.6% | 2.9% | Lopunny_Dudunsparce (online-6aea285/00); Lopunny_Dudunsparce (online-6a87237/06) |
| Crustle | 2.4% | 2.5% | Crustle (online-6aea285/00); Crustle (online-6aea6ad/00) |
| Mega_Excadrill | 2.4% | 2.5% | Mega_Excadrill (online-6ae901a/00); Mega_Excadrill (online-6af06b6/00) |
| Mega_Lucario | 2.3% | 2.4% | Mega_Lucario (online-6aea285/00); Mega_Lucario (online-6a87237/03) |
| Festival_Lead | 1.9% | 2.1% | Festival_Lead (online-6aea6ad/00); Festival_Lead (online-6aea3ff/00) |
| Dragapult_Blaziken | 1.8% | 2.0% | Dragapult_Blaziken (606/01); Dragapult_Blaziken (online-6aea285/00) |
| Greninja | 1.7% | 1.8% | Greninja (online-6aea285/00); Greninja (online-6ae901a/00) |
| Rocket_s_Honchkrow | 1.7% | 1.8% | Rocket_s_Honchkrow (online-6aea285/00); Rocket_s_Honchkrow (online-6af06b6/00) |
| Sharpedo_Toxtricity | 1.6% | 1.7% | Sharpedo_Toxtricity (online-6aea285/00); Sharpedo_Toxtricity (online-6ae901a/00) |

## Best new decks (built from scratch, no tournament ancestor)

Scratch islands are protected (they never receive tournament-derived decks), so these are the builder's own ideas. 'off-meta' = none of the main Pokemon is the core of a meta archetype. Judged against the same real field; the top ones are also in the verification table (role 'new').

| # | deck | off-meta | win vs field | win vs meta only | conservative | best matchups | worst matchups |
|---|---|---|---|---|---|---|---|
| 19 | Team Rocket's Houndoom / Houndoom | yes | 17.1% ±9.1 | 17.2% ±7.3 | - | Crustle (online-6a 33%, Festival_Lead (onl 33%, Mega_Rayquaza (onl 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |
| 20 | Blaziken ex / Darmanitan | no | 17.0% ±9.1 | 17.1% ±7.3 | - | Dragapult_Dudunspa 33%, Crustle (online-6a 25%, Mega_Rayquaza (onl 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |
| 21 | Blaziken ex / Darmanitan | no | 17.0% ±9.1 | 17.1% ±7.3 | - | Alakazam_Dudunspar 33%, Mega_Rayquaza (onl 17%, Mega_Rayquaza (onl 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |
| 22 | Mismagius / Azumarill | yes | 16.7% ±9.0 | 16.7% ±7.3 | - | Mega_Rayquaza (onl 17%, Mega_Rayquaza (onl 17%, Dragapult (578/01) 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |
| 23 | Bewear / Charmander | yes | 16.7% ±9.0 | 16.7% ±7.3 | - | Mega_Rayquaza (onl 17%, Mega_Rayquaza (onl 17%, Dragapult (578/01) 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |
| 24 | Sawsbuck / Surskit | yes | 16.7% ±9.0 | 16.7% ±7.3 | - | Mega_Rayquaza (onl 17%, Mega_Rayquaza (onl 17%, Dragapult (578/01) 17% | Mega_Rayquaza (onl 17%, Hydrapple ex / Meg 17%, Sharpedo_Toxtricit 17% |

### New: Team Rocket's Houndoom / Houndoom (#19, 17.1% vs field)

```
# Pokemon (17)
3 Houndoom [sv6pt5-8]
3 Houndour [sv6pt5-7]
4 Oricorio [sv8-26]
4 Team Rocket's Houndoom
3 Team Rocket's Houndour
# Trainer (27)
1 Amulet of Hope
4 Counter Gain [sv8-169]
4 Energy Retrieval [me4-108]
4 Grimsley's Move
4 Light Ball
4 N's PP Up
2 Special Red Card
4 Super Potion
# Energy (16)
16 Basic Fire Energy
```

### New: Blaziken ex / Darmanitan (#20, 17.0% vs field)

```
# Pokemon (16)
2 Blaziken ex
2 Combusken [sv9-23]
3 Darmanitan [zsv10pt5-14]
3 Darumaka [sv6-34]
3 Slugma [sv6-28]
3 Torchic [mep-56]
# Trainer (36)
4 Antique Armor Fossil
4 Caretaker
4 Colress's Tenacity
4 Energy Swatter
4 Hop's Bag
4 Lt. Surge's Bargain
4 Lumiose Galette
1 Nighttime Mine
2 Sacred Charm
1 Super Potion
4 Tool Scrapper [me4-115]
# Energy (8)
8 Basic Fire Energy
```

### New: Blaziken ex / Darmanitan (#21, 17.0% vs field)

```
# Pokemon (18)
2 Blaziken ex
2 Combusken [sv9-23]
4 Darmanitan [zsv10pt5-14]
3 Darumaka [sv6-34]
1 Erika's Tangela
3 Slugma [sv6-28]
3 Torchic [mep-56]
# Trainer (33)
4 Antique Armor Fossil
4 Caretaker
4 Colress's Tenacity
3 Energy Swatter
4 Hop's Bag
4 Lt. Surge's Bargain
4 Lumiose Galette
1 Nighttime Mine
1 Sacred Charm
4 Tool Scrapper [me4-115]
# Energy (9)
9 Basic Fire Energy
```

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Rayquaza (online-6aea6ad/00) | human seed | 0 (human) | 64.0% | ±8.4 | 60.3% ±6.5 | 188 |  |  |
| 2 | Alakazam / Dudunsparce | human | 2 (human) | 63.8% | ±11.5 | 64.2% ±9.1 | 160 |  |  |
| 3 | Alakazam / Dudunsparce | human | 2 (human) | 61.8% | ±11.4 | 61.6% ±9.1 | 160 |  |  |
| 4 | Alakazam_Dudunsparce (online-6ae901a/00) | human seed | 2 (human) | 61.3% | ±10.2 | 61.7% ±6.7 | 196 |  |  |
| 5 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 54.9% | ±11.4 | 59.3% ±9.1 | 160 |  |  |
| 6 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 54.8% | ±10.1 | 60.5% ±6.4 | 196 |  |  |
| 7 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 54.8% | ±11.8 | 54.9% ±9.1 | 160 |  |  |
| 8 | Ogerpon_Meganium_Hydrapple (online-6aea3ff/00) | human seed | 0 (human) | 51.9% | ±8.8 | 60.8% ±6.9 | 196 |  |  |
| 9 | Hydrapple ex / Meganium | human | 0 (human) | 50.1% | ±10.1 | 57.1% ±9.1 | 160 |  | thin line 1 Chikorita -> 2 Bayleef; thin line 1 Applin -> 2 Dipplin; thin line 1 Hoothoot -> 2 Noctowl |
| 10 | Hydrapple ex / Meganium | human | 0 (human) | 49.0% | ±10.2 | 57.0% ±9.1 | 160 |  | thin line 1 Hoothoot -> 2 Noctowl |
| 11 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 48.0% | ±11.5 | 50.1% ±8.8 | 160 |  |  |
| 12 | Alakazam / Dudunsparce | human | 2 (human) | 45.7% | ±11.2 | 49.8% ±8.7 | 160 |  |  |
| 13 | Basic_Box (online-6aea285/00) | human seed | 0 (human) | 45.3% | ±10.3 | 47.9% ±6.9 | 196 |  |  |
| 14 | Dragapult (581/01) | human seed | 2 (human) | 41.9% | ±10.8 | 40.1% ±7.0 | 196 |  |  |
| 15 | Basic_Box (582/01) | meta list | -1 (meta) | 39.6% | ±8.7 | 46.1% ±6.7 | 196 |  |  |
| 16 | Dragapult (578/01) | meta list | -1 (meta) | 34.1% | ±8.7 | 37.9% ±6.5 | 196 |  |  |
| 17 | Slowking (online-6ae901a/00) | human seed | 2 (human) | 29.8% | ±8.7 | 33.1% ±6.7 | 196 |  |  |
| 18 | Slowking (584/01) | meta list | -1 (meta) | 26.0% | ±8.3 | 29.6% ±5.9 | 196 |  |  |
| 19 | Team Rocket's Houndoom / Houndoom | scratch | 3 (scratch) | 17.1% | ±9.1 | 17.2% ±7.3 | 160 |  |  |
| 20 | Blaziken ex / Darmanitan | scratch | 3 (scratch) | 17.0% | ±9.1 | 17.1% ±7.3 | 160 |  |  |
| 21 | Blaziken ex / Darmanitan | scratch | 3 (scratch) | 17.0% | ±9.1 | 17.1% ±7.3 | 160 |  |  |
| 22 | Mismagius / Azumarill | scratch | 1 (scratch) | 16.7% | ±9.0 | 16.7% ±7.3 | 160 |  |  |
| 23 | Bewear / Charmander | scratch | 1 (scratch) | 16.7% | ±9.0 | 16.7% ±7.3 | 160 |  |  |
| 24 | Sawsbuck / Surskit | scratch | 1 (scratch) | 16.7% | ±9.0 | 16.7% ±7.3 | 160 |  |  |

## List sanity: 2 of 24 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Hydrapple ex / Meganium (#9): thin line 1 Chikorita -> 2 Bayleef; thin line 1 Applin -> 2 Dipplin; thin line 1 Hoothoot -> 2 Noctowl
- Hydrapple ex / Meganium (#10): thin line 1 Hoothoot -> 2 Noctowl

Built decks by origin: {'human': 8, 'scratch': 6}

### 1. Alakazam / Dudunsparce  (human, island 2)

final win 63.8% ±11.5; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 20, 'trainers': 31, 'rule_box': 3, 'stage2': 3}; human ancestors: Alakazam_Dudunsparce (online-6ae901a/00)

key cards: 4 Kadabra [me1-55], 4 Abra [me1-54], 3 Dunsparce [sv9-120], 3 Alakazam [mep-3], 2 Lillie's Clefairy ex, 2 Dudunsparce, 1 Genesect [sv6pt5-40], 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 67%, Mega_Rayquaza (online-6a 50%, Dragapult (578/01) 67%, Dragapult (581/01) 67%, Basic_Box (582/01) 67%, Basic_Box (online-6aea28 67%, Slowking (584/01) 83%, Slowking (online-6ae901a 83%, Ogerpon_Meganium_Hydrapp 67%, Ogerpon_Meganium_Hydrapp 67%, Alakazam_Dudunsparce (on 33%, Alakazam_Dudunsparce (on 50%, Talonflame_Dusknoir (onl 83%, Talonflame_Dusknoir (onl 67%, Dhelmise (online-6aea285 67%, Dhelmise (online-6ae901a 67%, N_s_Zoroark (online-6aea 67%, N_s_Zoroark (online-6ae9 83%, Dragapult_Dudunsparce (o 83%, Dragapult_Dudunsparce (o 83%, Lopunny_Dudunsparce (onl 50%, Lopunny_Dudunsparce (onl 33%, Crustle (online-6aea285/ 33%, Crustle (online-6aea6ad/ 83%

```
# Pokemon (20)
4 Abra [me1-54]
3 Alakazam [mep-3]
2 Dudunsparce
3 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Genesect [sv6pt5-40]
4 Kadabra [me1-55]
2 Lillie's Clefairy ex
# Trainer (31)
3 Battle Cage
2 Boss's Orders
3 Buddy-Buddy Poffin
4 Dawn
4 Hilda
4 Lillie's Pearl
4 Poké Pad
2 Rare Candy
1 Sacred Ash
1 Special Red Card
1 Strange Timepiece
1 Tate & Liza's Training
1 Wondrous Patch
# Energy (9)
2 Basic Psychic Energy [sv3pt5-207]
1 Enriching Energy
2 Mist Energy
4 Telepathic Psychic Energy
```

### 2. Alakazam / Dudunsparce  (human, island 2)

final win 61.8% ±11.4; {'type_name': 'Psychic', 'energy': 8, 'pokemon': 20, 'trainers': 32, 'rule_box': 3, 'stage2': 3}; human ancestors: Alakazam_Dudunsparce (online-6ae901a/00)

key cards: 4 Kadabra [me1-55], 4 Abra [me1-54], 3 Dunsparce [sv9-120], 3 Alakazam [mep-3], 2 Lillie's Clefairy ex, 2 Dudunsparce, 1 Genesect [sv6pt5-40], 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 50%, Dragapult (578/01) 67%, Dragapult (581/01) 83%, Basic_Box (582/01) 50%, Basic_Box (online-6aea28 67%, Slowking (584/01) 83%, Slowking (online-6ae901a 67%, Ogerpon_Meganium_Hydrapp 50%, Ogerpon_Meganium_Hydrapp 67%, Alakazam_Dudunsparce (on 83%, Alakazam_Dudunsparce (on 50%, Talonflame_Dusknoir (onl 67%, Talonflame_Dusknoir (onl 83%, Dhelmise (online-6aea285 50%, Dhelmise (online-6ae901a 83%, N_s_Zoroark (online-6aea 83%, N_s_Zoroark (online-6ae9 67%, Dragapult_Dudunsparce (o 83%, Dragapult_Dudunsparce (o 83%, Lopunny_Dudunsparce (onl 33%, Lopunny_Dudunsparce (onl 17%, Crustle (online-6aea285/ 17%, Crustle (online-6aea6ad/ 83%

```
# Pokemon (20)
4 Abra [me1-54]
3 Alakazam [mep-3]
2 Dudunsparce
3 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Genesect [sv6pt5-40]
4 Kadabra [me1-55]
2 Lillie's Clefairy ex
# Trainer (32)
4 Battle Cage
2 Boss's Orders
4 Buddy-Buddy Poffin
4 Dawn
4 Hilda
4 Lillie's Pearl
4 Poké Pad
2 Rare Candy
1 Sacred Ash
1 Special Red Card
2 Wondrous Patch
# Energy (8)
2 Basic Psychic Energy [sv3pt5-207]
1 Enriching Energy
1 Mist Energy
4 Telepathic Psychic Energy
```

### 3. Talonflame ex / Mega Kangaskhan ex  (human, island 0)

final win 54.9% ±11.4; {'type_name': 'Fire', 'energy': 15, 'pokemon': 16, 'trainers': 29, 'rule_box': 16, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea6ad/00)

key cards: 3 Mega Kangaskhan ex [me1-104], 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Latias ex, 2 Ethan's Ho-Oh ex, 1 Iron Thorns ex, 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 33%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 83%, Dragapult (581/01) 50%, Basic_Box (582/01) 67%, Basic_Box (online-6aea28 67%, Slowking (584/01) 67%, Slowking (online-6ae901a 67%, Ogerpon_Meganium_Hydrapp 50%, Ogerpon_Meganium_Hydrapp 67%, Alakazam_Dudunsparce (on 50%, Alakazam_Dudunsparce (on 67%, Talonflame_Dusknoir (onl 50%, Talonflame_Dusknoir (onl 83%, Dhelmise (online-6aea285 67%, Dhelmise (online-6ae901a 67%, N_s_Zoroark (online-6aea 17%, N_s_Zoroark (online-6ae9 67%, Dragapult_Dudunsparce (o 33%, Dragapult_Dudunsparce (o 67%, Lopunny_Dudunsparce (onl 67%, Lopunny_Dudunsparce (onl 67%, Crustle (online-6aea285/ 50%, Crustle (online-6aea6ad/ 83%

```
# Pokemon (16)
1 Bloodmoon Ursaluna ex
2 Ethan's Ho-Oh ex
1 Fezandipiti ex
1 Iron Thorns ex
2 Latias ex
3 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (29)
1 Adventure Lantern
1 Boss's Orders
2 Crispin
4 Cyrano
4 Energy Switch [me1-115]
1 Jamming Tower [sv6-153]
2 Judge
4 Legendary Pyroduct
2 Lillie's Determination
1 Occa Berry
2 Switch
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
10 Basic Fire Energy
5 Basic Lightning Energy
```

### 4. Talonflame ex / Mega Kangaskhan ex  (human, island 0)

final win 54.8% ±11.8; {'type_name': 'Fire', 'energy': 14, 'pokemon': 20, 'trainers': 26, 'rule_box': 16, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea6ad/00)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Latios [me1-101], 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Latias ex, 2 Ethan's Ho-Oh ex, 1 Shroodle [sv8-120]

per opponent: Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 83%, Dragapult (581/01) 50%, Basic_Box (582/01) 67%, Basic_Box (online-6aea28 67%, Slowking (584/01) 83%, Slowking (online-6ae901a 50%, Ogerpon_Meganium_Hydrapp 17%, Ogerpon_Meganium_Hydrapp 33%, Alakazam_Dudunsparce (on 33%, Alakazam_Dudunsparce (on 33%, Talonflame_Dusknoir (onl 50%, Talonflame_Dusknoir (onl 83%, Dhelmise (online-6aea285 83%, Dhelmise (online-6ae901a 67%, N_s_Zoroark (online-6aea 33%, N_s_Zoroark (online-6ae9 33%, Dragapult_Dudunsparce (o 33%, Dragapult_Dudunsparce (o 50%, Lopunny_Dudunsparce (onl 50%, Lopunny_Dudunsparce (onl 33%, Crustle (online-6aea285/ 67%, Crustle (online-6aea6ad/ 67%

```
# Pokemon (20)
1 Bloodmoon Ursaluna ex
2 Ethan's Ho-Oh ex
1 Fezandipiti ex
1 Iron Thorns ex
2 Latias ex
3 Latios [me1-101]
3 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
1 Shroodle [sv8-120]
2 Talonflame ex
# Trainer (26)
1 Adventure Lantern
2 Boss's Orders
2 Crispin
3 Cyrano
4 Energy Switch [me1-115]
1 Jamming Tower [sv6-153]
2 Judge
3 Legendary Pyroduct
1 Lillie's Determination
1 Night Stretcher
2 Switch
3 Ultra Ball
1 Unfair Stamp
# Energy (14)
10 Basic Fire Energy
4 Basic Lightning Energy
```

### 5. Hydrapple ex / Meganium  (human, island 0)

final win 50.1% ±10.1; {'type_name': 'Grass', 'energy': 13, 'pokemon': 19, 'trainers': 28, 'rule_box': 8, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6aea3ff/00); sanity: thin line 1 Chikorita -> 2 Bayleef; thin line 1 Applin -> 2 Dipplin; thin line 1 Hoothoot -> 2 Noctowl

key cards: 4 Teal Mask Ogerpon ex, 2 Noctowl [sv8pt5-78], 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 1 Meowth ex, 1 Hoothoot [sv7-114], 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 67%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 67%, Dragapult (581/01) 67%, Basic_Box (582/01) 67%, Basic_Box (online-6aea28 50%, Slowking (584/01) 67%, Slowking (online-6ae901a 83%, Ogerpon_Meganium_Hydrapp 33%, Ogerpon_Meganium_Hydrapp 33%, Alakazam_Dudunsparce (on 33%, Alakazam_Dudunsparce (on 50%, Talonflame_Dusknoir (onl 50%, Talonflame_Dusknoir (onl 83%, Dhelmise (online-6aea285 67%, Dhelmise (online-6ae901a 67%, N_s_Zoroark (online-6aea 83%, N_s_Zoroark (online-6ae9 50%, Dragapult_Dudunsparce (o 50%, Dragapult_Dudunsparce (o 83%, Lopunny_Dudunsparce (onl 50%, Lopunny_Dudunsparce (onl 17%, Crustle (online-6aea285/ 17%, Crustle (online-6aea6ad/ 17%

```
# Pokemon (19)
1 Applin [sv6-17]
1 Bayleef [me2pt5-9]
1 Bayleef [me1-9]
1 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
1 Hoothoot [sv7-114]
2 Hydrapple ex
2 Meganium [me1-10]
1 Meowth ex
2 Noctowl [sv8pt5-78]
4 Teal Mask Ogerpon ex
# Trainer (28)
2 Boss's Orders
1 Briar
4 Bug Catching Set
1 Dawn
3 Forest of Vitality
1 Future Booster Energy Capsule
2 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
2 Poké Pad
1 Team Rocket's Hypnotizer
4 Ultra Ball
1 Unfair Stamp
# Energy (13)
13 Basic Grass Energy
```

### 6. Hydrapple ex / Meganium  (human, island 0)

final win 49.0% ±10.2; {'type_name': 'Grass', 'energy': 12, 'pokemon': 23, 'trainers': 25, 'rule_box': 8, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6aea3ff/00); sanity: thin line 1 Hoothoot -> 2 Noctowl

key cards: 4 Teal Mask Ogerpon ex, 3 Dipplin [sv8pt5-10], 2 Noctowl [sv8pt5-78], 2 Meganium [me1-10], 2 Hydrapple ex, 2 Applin [sv6-17], 1 Nacli, 1 Meowth ex

per opponent: Mega_Rayquaza (online-6a 67%, Mega_Rayquaza (online-6a 50%, Dragapult (578/01) 50%, Dragapult (581/01) 83%, Basic_Box (582/01) 50%, Basic_Box (online-6aea28 67%, Slowking (584/01) 83%, Slowking (online-6ae901a 67%, Ogerpon_Meganium_Hydrapp 33%, Ogerpon_Meganium_Hydrapp 50%, Alakazam_Dudunsparce (on 33%, Alakazam_Dudunsparce (on 83%, Talonflame_Dusknoir (onl 33%, Talonflame_Dusknoir (onl 50%, Dhelmise (online-6aea285 50%, Dhelmise (online-6ae901a 83%, N_s_Zoroark (online-6aea 50%, N_s_Zoroark (online-6ae9 83%, Dragapult_Dudunsparce (o 33%, Dragapult_Dudunsparce (o 67%, Lopunny_Dudunsparce (onl 83%, Lopunny_Dudunsparce (onl 50%, Crustle (online-6aea285/ 17%, Crustle (online-6aea6ad/ 17%

```
# Pokemon (23)
2 Applin [sv6-17]
1 Bayleef [me2pt5-9]
1 Bayleef [me1-9]
1 Chikorita [me2pt5-8]
1 Chikorita [me1-8]
3 Dipplin [sv8pt5-10]
1 Fezandipiti ex
1 Hoothoot [sv7-114]
2 Hydrapple ex
2 Meganium [me1-10]
1 Meowth ex
1 Nacli
2 Noctowl [sv8pt5-78]
4 Teal Mask Ogerpon ex
# Trainer (25)
2 Boss's Orders
1 Briar
4 Bug Catching Set
1 Dawn
3 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (12)
12 Basic Grass Energy
```
