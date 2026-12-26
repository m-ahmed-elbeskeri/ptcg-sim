# Deck builder report: vast_next_u3242_final

- pilot: `py/python/train/runs/vast_next/latest.pt` (update 3754), raw policy both seats for screening/final; verification `search:CKPT,mode=is,sims=64,leaves=8,batch=2048`
- search: 22 generations, 108.5 min, 1,792,296 games, 5834 decks evaluated
- archive cells per island: 0 (human) 46, 1 (scratch) 79, 2 (human) 40, 3 (scratch) 79, 4 (human) 43, 5 (scratch) 81, 6 (human) 56, 7 (scratch) 89
- objective (search): weighted mean - 0.5 * weighted std over field matchups; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)

## Field (frozen for the final evaluation)

| deck | weight | kind |
|---|---|---|
| Dragapult (606/03) | 0.104 | meta |
| Basic_Box (606/21) | 0.033 | meta |
| Dragapult_Dusknoir (606/05) | 0.031 | meta |
| N_s_Zoroark (606/16) | 0.030 | meta |
| Alakazam_Dudunsparce (584/09) | 0.078 | meta |
| Dragapult_Blaziken (606/01) | 0.024 | meta |
| Dragapult_Dudunsparce (606/23) | 0.029 | meta |
| Festival_Lead (606/10) | 0.019 | meta |
| Raging_Bolt_Ogerpon (581/36) | 0.016 | meta |
| Hydrapple (584/11) | 0.014 | meta |
| Hydrapple ex / Meganium | 0.333 | elite |
| Hydrapple ex / Meganium | 0.074 | elite |
| Hydrapple ex / Meganium | 0.032 | elite |
| Dragapult ex / Dudunsparce ex | 0.034 | elite |
| Hydrapple ex / Meganium | 0.032 | elite |
| Dragapult ex / Dudunsparce ex | 0.132 | elite |

## Ranking (final evaluation)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 6 (human) | 59.4% | ±2.3 | 60.5% ±2.4 | 0.554 | 4096 | 58.7% ±6.4 (n=512) |
| 2 | Dragapult (606/11) | human seed | 0 (human) | 57.1% | ±2.4 | 62.1% ±2.4 | 0.533 | 4096 | 53.9% ±6.8 (n=512) |
| 3 | Dragapult ex / Dudunsparce ex | human | 5 (scratch) | 55.5% | ±2.4 | 59.4% ±2.4 | 0.513 | 4096 | 51.6% ±6.7 (n=512) |
| 4 | Dragapult_Dudunsparce (584/05) | human seed | 4 (human) | 55.0% | ±2.4 | 60.7% ±2.4 | 0.507 | 4096 |  |
| 5 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 55.2% | ±2.4 | 59.3% ±2.4 | 0.505 | 4096 | 53.2% ±6.7 (n=512) |
| 6 | Dragapult ex / Dudunsparce | human | 0 (human) | 54.5% | ±2.4 | 59.9% ±2.4 | 0.503 | 4096 | 54.1% ±6.7 (n=512) |
| 7 | Hydrapple ex / Meganium | human | 4 (human) | 54.4% | ±2.4 | 56.7% ±2.4 | 0.498 | 4096 |  |
| 8 | Alakazam_Dudunsparce (584/64) | human seed | 0 (human) | 55.9% | ±2.3 | 49.7% ±2.3 | 0.493 | 4096 |  |
| 9 | Dragapult ex / Budew | human | 0 (human) | 53.6% | ±2.4 | 55.6% ±2.4 | 0.492 | 4096 |  |
| 10 | Dragapult ex / Dudunsparce ex | human | 7 (scratch) | 52.7% | ±2.4 | 58.5% ±2.4 | 0.484 | 4096 |  |
| 11 | Hydrapple (584/22) | human seed | 2 (human) | 53.7% | ±2.4 | 63.7% ±2.4 | 0.484 | 4096 |  |
| 12 | Dragapult ex / Dudunsparce ex | human | 5 (scratch) | 52.7% | ±2.4 | 58.9% ±2.4 | 0.483 | 4096 |  |
| 13 | Hydrapple ex / Meganium | human | 3 (scratch) | 53.0% | ±2.4 | 61.6% ±2.4 | 0.483 | 4096 |  |
| 14 | Dragapult ex / Dudunsparce ex | human | 6 (human) | 52.6% | ±2.4 | 57.8% ±2.4 | 0.480 | 4096 |  |
| 15 | Hydrapple ex / Meganium | human | 3 (scratch) | 52.7% | ±2.4 | 63.5% ±2.4 | 0.474 | 4096 |  |
| 16 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 51.1% | ±2.4 | 51.5% ±2.4 | 0.470 | 4096 |  |
| 17 | Dragapult ex / Dudunsparce ex | human | 6 (human) | 51.6% | ±2.4 | 56.3% ±2.4 | 0.467 | 4096 |  |
| 18 | Dragapult ex / Dudunsparce ex | human | 7 (scratch) | 51.5% | ±2.4 | 54.0% ±2.3 | 0.461 | 4096 |  |
| 19 | Dragapult ex / Dudunsparce | human | 2 (human) | 49.8% | ±2.4 | 57.7% ±2.4 | 0.449 | 4096 |  |
| 20 | Hydrapple ex / Meganium | human | 4 (human) | 49.9% | ±2.4 | 59.2% ±2.4 | 0.434 | 4096 |  |
| 21 | Dragapult_Blaziken (606/06) | human seed | 2 (human) | 48.0% | ±2.4 | 54.4% ±2.4 | 0.434 | 4096 |  |
| 22 | Dragapult_Dusknoir (606/12) | human seed | 4 (human) | 46.1% | ±2.4 | 48.3% ±2.4 | 0.426 | 4096 |  |
| 23 | Mega_Rayquaza (569/17) | human seed | 4 (human) | 43.9% | ±2.3 | 55.6% ±2.4 | 0.384 | 4096 |  |
| 24 | Basic_Box (584/19) | human seed | 2 (human) | 41.0% | ±2.3 | 54.5% ±2.4 | 0.353 | 4096 |  |
| 25 | Dhelmise (584/12) | human seed | 6 (human) | 38.5% | ±2.2 | 48.8% ±2.4 | 0.320 | 4096 |  |
| 26 | Raging_Bolt_Ogerpon (569/07) | human seed | 0 (human) | 35.7% | ±2.2 | 45.7% ±2.3 | 0.289 | 4096 |  |
| 27 | Festival_Lead (606/28) | human seed | 6 (human) | 32.0% | ±2.2 | 34.3% ±2.1 | 0.251 | 4096 |  |
| 28 | N_s_Zoroark (606/26) | human seed | 6 (human) | 10.5% | ±1.3 | 15.9% ±1.7 | 0.078 | 4096 |  |

## Best built deck vs its seed decks (same opponents, same seeds)

| seed | why | field | built | seed | diff | 95% CI | significant |
|---|---|---|---|---|---|---|---|
| Hydrapple (584/22) | ancestor seed | evolved field | 59.4% | 53.7% | +5.7 | ±3.3 | yes |
| Hydrapple (584/22) | ancestor seed | meta only | 60.5% | 63.7% | -3.1 | ±3.4 | no |
| Dragapult (606/11) | best seed overall | evolved field | 59.4% | 57.1% | +2.4 | ±3.3 | no |
| Dragapult (606/11) | best seed overall | meta only | 60.5% | 62.1% | -1.6 | ±3.4 | no |

Built decks by origin: {'human': 16}

### 1. Hydrapple ex / Meganium  (human, island 6)

win 59.4% ±2.3; {'type_name': 'Grass', 'energy': 18, 'pokemon': 19, 'trainers': 23, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Bayleef [me1-9], 2 Applin [sv6-17], 1 Fezandipiti ex

per opponent: Dragapult (606/03) 55%, Basic_Box (606/21) 64%, Dragapult_Dusknoir (606/ 55%, N_s_Zoroark (606/16) 89%, Alakazam_Dudunsparce (58 50%, Dragapult_Blaziken (606/ 57%, Dragapult_Dudunsparce (6 55%, Festival_Lead (606/10) 65%, Raging_Bolt_Ogerpon (581 74%, Hydrapple (584/11) 62%, Hydrapple ex / Meganium 66%, Hydrapple ex / Meganium 53%, Hydrapple ex / Meganium 53%, Dragapult ex / Dudunspar 50%, Hydrapple ex / Meganium 59%, Dragapult ex / Dudunspar 52%

```
# Pokemon (19)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
1 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (23)
3 Boss's Orders
4 Bug Catching Set
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (18)
6 Basic Grass Energy
12 Grass Energy
```

### 3. Dragapult ex / Dudunsparce ex  (human, island 5)

win 55.5% ±2.4; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 23, 'trainers': 28, 'rule_box': 6, 'stage2': 3}; human ancestors: Dragapult_Dudunsparce (584/05)

key cards: 4 Dreepy, 4 Drakloak, 4 Budew [me2pt5-16], 3 Dragapult ex, 2 Munkidori, 2 Dunsparce [sv8pt5-79], 1 Meowth ex, 1 Fezandipiti ex

per opponent: Dragapult (606/03) 46%, Basic_Box (606/21) 74%, Dragapult_Dusknoir (606/ 61%, N_s_Zoroark (606/16) 83%, Alakazam_Dudunsparce (58 55%, Dragapult_Blaziken (606/ 60%, Dragapult_Dudunsparce (6 54%, Festival_Lead (606/10) 79%, Raging_Bolt_Ogerpon (581 76%, Hydrapple (584/11) 48%, Hydrapple ex / Meganium 56%, Hydrapple ex / Meganium 57%, Hydrapple ex / Meganium 53%, Dragapult ex / Dudunspar 45%, Hydrapple ex / Meganium 49%, Dragapult ex / Dudunspar 49%

```
# Pokemon (23)
4 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
1 Dudunsparce
1 Dudunsparce ex
2 Dunsparce [sv8pt5-79]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
# Trainer (28)
3 Boss's Orders
3 Buddy-Buddy Poffin
2 Crispin
1 Judge
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
3 Risky Ruins
1 Rosa's Encouragement
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
1 Basic Psychic Energy [sv3pt5-207]
2 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 5. Dragapult ex / Dudunsparce ex  (human, island 4)

win 55.2% ±2.4; {'type_name': 'Psychic', 'energy': 8, 'pokemon': 23, 'trainers': 29, 'rule_box': 6, 'stage2': 3}; human ancestors: Dragapult_Dudunsparce (584/05)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 2 Munkidori, 2 Dunsparce [sv8pt5-79], 2 Budew [me2pt5-16], 1 Shaymin [sv10-10], 1 Meowth ex

per opponent: Dragapult (606/03) 43%, Basic_Box (606/21) 78%, Dragapult_Dusknoir (606/ 59%, N_s_Zoroark (606/16) 85%, Alakazam_Dudunsparce (58 63%, Dragapult_Blaziken (606/ 56%, Dragapult_Dudunsparce (6 52%, Festival_Lead (606/10) 79%, Raging_Bolt_Ogerpon (581 78%, Hydrapple (584/11) 47%, Hydrapple ex / Meganium 53%, Hydrapple ex / Meganium 57%, Hydrapple ex / Meganium 49%, Dragapult ex / Dudunspar 51%, Hydrapple ex / Meganium 45%, Dragapult ex / Dudunspar 53%

```
# Pokemon (23)
1 Articuno [mep-97]
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
1 Dudunsparce
1 Dudunsparce ex
2 Dunsparce [sv8pt5-79]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
1 Shaymin [sv10-10]
# Trainer (29)
3 Boss's Orders
3 Buddy-Buddy Poffin
2 Crispin
1 Dawn
1 Judge
4 Lillie's Determination
4 Night Stretcher
4 Poké Pad
3 Risky Ruins
3 Ultra Ball
1 Unfair Stamp
# Energy (8)
2 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 6. Dragapult ex / Dudunsparce  (human, island 0)

win 54.5% ±2.4; {'type_name': 'Psychic', 'energy': 10, 'pokemon': 20, 'trainers': 30, 'rule_box': 5, 'stage2': 3}; human ancestors: Dragapult (606/11)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 3 Budew [me2pt5-16], 2 Munkidori, 1 Meowth ex, 1 Fezandipiti ex, 1 Dunsparce [sv9-120]

per opponent: Dragapult (606/03) 51%, Basic_Box (606/21) 49%, Dragapult_Dusknoir (606/ 69%, N_s_Zoroark (606/16) 86%, Alakazam_Dudunsparce (58 58%, Dragapult_Blaziken (606/ 66%, Dragapult_Dudunsparce (6 59%, Festival_Lead (606/10) 83%, Raging_Bolt_Ogerpon (581 53%, Hydrapple (584/11) 48%, Hydrapple ex / Meganium 50%, Hydrapple ex / Meganium 48%, Hydrapple ex / Meganium 48%, Dragapult ex / Dudunspar 57%, Hydrapple ex / Meganium 50%, Dragapult ex / Dudunspar 55%

```
# Pokemon (20)
3 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
1 Dudunsparce
1 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
# Trainer (30)
3 Boss's Orders
3 Buddy-Buddy Poffin
3 Crispin
2 Crushing Hammer [me3-71]
1 Judge
4 Lillie's Determination
2 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Rosa's Encouragement
4 Ultra Ball
1 Unfair Stamp
# Energy (10)
1 Basic Fire Energy
3 Darkness Energy
3 Fire Energy
3 Psychic Energy
```
