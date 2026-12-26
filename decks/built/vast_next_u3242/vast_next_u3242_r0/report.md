# Deck builder report: vast_next_u3242_r0

- pilot: `py/python/train/runs/vast_next/day_snapshot.pt` (update 3242), raw policy both seats for screening/final
- search: 10 generations, 45.7 min, 818,040 games, 2762 decks evaluated
- archive cells per island: 0 (human) 22, 1 (scratch) 53, 2 (human) 26, 3 (scratch) 67, 4 (human) 35, 5 (scratch) 56, 6 (human) 30, 7 (scratch) 55
- objective (search): weighted mean - 0.5 * weighted std over field matchups; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)

## Field (frozen for the final evaluation)

| deck | weight | kind |
|---|---|---|
| Dragapult (606/03) | 0.198 | meta |
| Basic_Box (606/21) | 0.033 | meta |
| Dragapult_Dusknoir (606/05) | 0.031 | meta |
| N_s_Zoroark (606/16) | 0.030 | meta |
| Alakazam_Dudunsparce (584/09) | 0.027 | meta |
| Dragapult_Blaziken (606/01) | 0.024 | meta |
| Dragapult_Dudunsparce (606/23) | 0.024 | meta |
| Festival_Lead (606/10) | 0.019 | meta |
| Raging_Bolt_Ogerpon (581/36) | 0.016 | meta |
| Hydrapple (584/11) | 0.014 | meta |
| Hydrapple ex / Meganium | 0.086 | elite |
| Dragapult ex / Dudunsparce | 0.039 | elite |
| Hydrapple ex / Meganium | 0.033 | elite |
| Dragapult ex / Dudunsparce | 0.097 | elite |
| Dragapult ex / Dudunsparce | 0.200 | elite |
| Hydrapple ex / Meganium | 0.146 | elite |

## Ranking (final evaluation)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 58.5% | ±5.1 | 65.9% ±4.7 | 0.545 | 1280 |  |
| 2 | Hydrapple ex / Meganium | human | 3 (scratch) | 57.8% | ±9.0 | 66.2% ±4.7 | 0.532 | 1280 |  |
| 3 | Dragapult (606/11) | human seed | 0 (human) | 54.3% | ±4.2 | 61.5% ±4.8 | 0.499 | 1024 |  |
| 4 | Dragapult ex / Dudunsparce | human | 0 (human) | 54.1% | ±9.9 | 60.5% ±4.8 | 0.497 | 1280 |  |
| 5 | Hydrapple ex / Meganium | human | 2 (human) | 54.4% | ±4.7 | 58.1% ±4.7 | 0.490 | 1280 |  |
| 6 | Dragapult ex / Dudunsparce | human | 4 (human) | 51.9% | ±4.2 | 58.3% ±4.8 | 0.472 | 1024 |  |
| 7 | Hydrapple ex / Meganium | human | 2 (human) | 51.8% | ±14.4 | 54.6% ±4.8 | 0.468 | 1280 |  |
| 8 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 50.8% | ±4.2 | 59.3% ±4.7 | 0.448 | 1024 |  |
| 9 | Hydrapple (584/22) | human seed | 2 (human) | 51.5% | ±4.1 | 54.9% ±4.5 | 0.442 | 1024 |  |
| 10 | Dragapult ex / Dudunsparce ex | human | 5 (scratch) | 49.8% | ±4.2 | 57.8% ±4.8 | 0.438 | 1024 |  |
| 11 | Dragapult ex / Dudunsparce | human | 0 (human) | 48.4% | ±19.5 | 54.4% ±4.8 | 0.436 | 1280 |  |
| 12 | Dragapult_Blaziken (606/06) | human seed | 2 (human) | 48.0% | ±4.2 | 55.4% ±4.9 | 0.434 | 1024 |  |
| 13 | Dragapult_Dudunsparce (584/05) | human seed | 4 (human) | 49.0% | ±4.2 | 58.1% ±4.7 | 0.432 | 1024 |  |
| 14 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 48.3% | ±4.2 | 59.7% ±4.8 | 0.428 | 1024 |  |
| 15 | Hydrapple ex / Meganium | human | 2 (human) | 48.0% | ±4.2 | 56.4% ±4.8 | 0.426 | 1024 |  |
| 16 | Banette / Sinistcha | human | 6 (human) | 49.8% | ±4.1 | 49.0% ±4.9 | 0.423 | 1024 |  |
| 17 | Hydrapple ex / Meganium | human | 3 (scratch) | 47.5% | ±4.2 | 53.4% ±4.7 | 0.419 | 1024 |  |
| 18 | Dhelmise (584/12) | human seed | 6 (human) | 51.0% | ±4.0 | 54.3% ±4.6 | 0.419 | 1024 |  |
| 19 | Dragapult ex / Dudunsparce ex | human | 5 (scratch) | 46.5% | ±4.2 | 57.2% ±4.8 | 0.410 | 1024 |  |
| 20 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 45.3% | ±4.2 | 53.1% ±4.8 | 0.408 | 1024 |  |
| 21 | Dragapult_Dusknoir (606/12) | human seed | 4 (human) | 43.2% | ±4.1 | 47.1% ±4.7 | 0.385 | 1024 |  |
| 22 | Banette / Sinistcha | human | 6 (human) | 45.6% | ±4.1 | 47.7% ±4.8 | 0.380 | 1024 |  |
| 23 | Basic_Box (584/19) | human seed | 2 (human) | 46.7% | ±4.0 | 55.7% ±4.8 | 0.374 | 1024 |  |
| 24 | Alakazam_Dudunsparce (584/64) | human seed | 0 (human) | 43.9% | ±4.1 | 44.8% ±4.4 | 0.371 | 1024 |  |
| 25 | Mega_Rayquaza (569/17) | human seed | 4 (human) | 42.8% | ±4.1 | 53.8% ±4.9 | 0.357 | 1024 |  |
| 26 | Raging_Bolt_Ogerpon (569/07) | human seed | 0 (human) | 33.3% | ±3.9 | 43.5% ±4.8 | 0.277 | 1024 |  |
| 27 | Festival_Lead (606/28) | human seed | 6 (human) | 30.2% | ±3.6 | 34.1% ±3.9 | 0.225 | 1024 |  |
| 28 | N_s_Zoroark (606/26) | human seed | 6 (human) | 13.8% | ±2.9 | 16.5% ±3.3 | 0.112 | 1024 |  |

## Best built deck vs its seed decks (same opponents, same seeds)

| seed | why | field | built | seed | diff | 95% CI | significant |
|---|---|---|---|---|---|---|---|
| Dragapult (606/11) | ancestor seed | evolved field | 58.5% | 54.3% | +4.1 | ±6.6 | no |
| Dragapult (606/11) | ancestor seed | meta only | 65.9% | 61.5% | +4.4 | ±6.7 | no |

Built decks by origin: {'human': 16}

### 1. Dragapult ex / Dudunsparce  (human, island 1)

win 58.5% ±5.1; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 20, 'trainers': 31, 'rule_box': 5, 'stage2': 3}; human ancestors: Dragapult (606/11)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 2 Munkidori, 2 Dudunsparce, 2 Budew [me2pt5-16], 1 Meowth ex, 1 Fezandipiti ex

per opponent: Dragapult (606/03) 65%, Basic_Box (606/21) 65%, Dragapult_Dusknoir (606/ 73%, N_s_Zoroark (606/16) 82%, Alakazam_Dudunsparce (58 47%, Dragapult_Blaziken (606/ 59%, Dragapult_Dudunsparce (6 68%, Festival_Lead (606/10) 80%, Raging_Bolt_Ogerpon (581 61%, Hydrapple (584/11) 56%, Hydrapple ex / Meganium 53%, Dragapult ex / Dudunspar 50%, Hydrapple ex / Meganium 48%, Dragapult ex / Dudunspar 55%, Dragapult ex / Dudunspar 53%, Hydrapple ex / Meganium 55%

```
# Pokemon (20)
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
2 Dudunsparce
1 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
# Trainer (31)
4 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
4 Crushing Hammer [me3-71]
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
1 Risky Ruins
1 Rosa's Encouragement
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
3 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 2. Hydrapple ex / Meganium  (human, island 3)

win 57.8% ±9.0; {'type_name': 'Grass', 'energy': 14, 'pokemon': 20, 'trainers': 26, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Dragapult (606/03) 61%, Basic_Box (606/21) 85%, Dragapult_Dusknoir (606/ 62%, N_s_Zoroark (606/16) 88%, Alakazam_Dudunsparce (58 56%, Dragapult_Blaziken (606/ 62%, Dragapult_Dudunsparce (6 65%, Festival_Lead (606/10) 56%, Raging_Bolt_Ogerpon (581 79%, Hydrapple (584/11) 53%, Hydrapple ex / Meganium 50%, Dragapult ex / Dudunspar 47%, Hydrapple ex / Meganium 51%, Dragapult ex / Dudunspar 58%, Dragapult ex / Dudunspar 51%, Hydrapple ex / Meganium 56%

```
# Pokemon (20)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (26)
2 Boss's Orders
1 Briar
4 Bug Catching Set
4 Forest of Vitality
1 Judge
4 Lillie's Determination
3 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (14)
3 Basic Grass Energy
11 Grass Energy
```

### 4. Dragapult ex / Dudunsparce  (human, island 0)

win 54.1% ±9.9; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 20, 'trainers': 31, 'rule_box': 5, 'stage2': 3}; human ancestors: Dragapult (606/11)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 2 Munkidori, 2 Dudunsparce, 2 Budew [me2pt5-16], 1 Meowth ex, 1 Fezandipiti ex

per opponent: Dragapult (606/03) 55%, Basic_Box (606/21) 52%, Dragapult_Dusknoir (606/ 73%, N_s_Zoroark (606/16) 89%, Alakazam_Dudunsparce (58 58%, Dragapult_Blaziken (606/ 55%, Dragapult_Dudunsparce (6 58%, Festival_Lead (606/10) 77%, Raging_Bolt_Ogerpon (581 48%, Hydrapple (584/11) 50%, Hydrapple ex / Meganium 42%, Dragapult ex / Dudunspar 45%, Hydrapple ex / Meganium 43%, Dragapult ex / Dudunspar 50%, Dragapult ex / Dudunspar 54%, Hydrapple ex / Meganium 55%

```
# Pokemon (20)
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
2 Dudunsparce
1 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
# Trainer (31)
3 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
3 Crushing Hammer [me3-71]
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
1 Risky Ruins
2 Rosa's Encouragement
1 Special Red Card
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
3 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 5. Hydrapple ex / Meganium  (human, island 2)

win 54.4% ±4.7; {'type_name': 'Grass', 'energy': 14, 'pokemon': 21, 'trainers': 25, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Dragapult (606/03) 42%, Basic_Box (606/21) 82%, Dragapult_Dusknoir (606/ 57%, N_s_Zoroark (606/16) 92%, Alakazam_Dudunsparce (58 47%, Dragapult_Blaziken (606/ 53%, Dragapult_Dudunsparce (6 64%, Festival_Lead (606/10) 53%, Raging_Bolt_Ogerpon (581 80%, Hydrapple (584/11) 52%, Hydrapple ex / Meganium 49%, Dragapult ex / Dudunspar 52%, Hydrapple ex / Meganium 50%, Dragapult ex / Dudunspar 57%, Dragapult ex / Dudunspar 58%, Hydrapple ex / Meganium 52%

```
# Pokemon (21)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
1 Lycanroc [sv9-85]
2 Meganium [me1-10]
2 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (25)
3 Boss's Orders
1 Briar
4 Bug Catching Set
1 Dawn
3 Forest of Vitality
1 Judge
4 Lillie's Determination
3 Night Stretcher
1 Poké Pad
3 Ultra Ball
1 Unfair Stamp
# Energy (14)
3 Basic Grass Energy
11 Grass Energy
```

### 6. Dragapult ex / Dudunsparce  (human, island 4)

win 51.9% ±4.2; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 21, 'trainers': 30, 'rule_box': 5, 'stage2': 3}; human ancestors: Dragapult_Dudunsparce (584/05)

key cards: 4 Drakloak, 3 Dreepy, 3 Dragapult ex, 2 Munkidori, 2 Dunsparce [sv8pt5-79], 2 Budew [me2pt5-16], 1 Shaymin [sv10-10], 1 Pikachu [me55-46]

per opponent: Dragapult (606/03) 59%, Basic_Box (606/21) 38%, Dragapult_Dusknoir (606/ 68%, N_s_Zoroark (606/16) 77%, Alakazam_Dudunsparce (58 53%, Dragapult_Blaziken (606/ 55%, Dragapult_Dudunsparce (6 56%, Festival_Lead (606/10) 77%, Raging_Bolt_Ogerpon (581 48%, Hydrapple (584/11) 44%, Hydrapple ex / Meganium 39%, Dragapult ex / Dudunspar 42%, Hydrapple ex / Meganium 33%, Dragapult ex / Dudunspar 52%, Dragapult ex / Dudunspar 50%, Hydrapple ex / Meganium 50%

```
# Pokemon (21)
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
3 Dreepy
1 Dudunsparce
2 Dunsparce [sv8pt5-79]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
1 Pikachu [me55-46]
1 Shaymin [sv10-10]
# Trainer (30)
3 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
1 Dawn
2 Judge
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Rosa's Encouragement
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
3 Darkness Energy
3 Fire Energy
3 Psychic Energy
```
