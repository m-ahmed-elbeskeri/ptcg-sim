# Deck builder report: vast_next_u3242_r1

- pilot: `py/python/train/runs/vast_next/latest.pt` (update 3501), raw policy both seats for screening/final
- search: 10 generations, 45.2 min, 823,228 games, 2762 decks evaluated
- archive cells per island: 0 (human) 35, 1 (scratch) 59, 2 (human) 28, 3 (scratch) 61, 4 (human) 22, 5 (scratch) 58, 6 (human) 42, 7 (scratch) 55
- objective (search): weighted mean - 0.5 * weighted std over field matchups; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)

## Field (frozen for the final evaluation)

| deck | weight | kind |
|---|---|---|
| Dragapult (606/03) | 0.110 | meta |
| Basic_Box (606/21) | 0.033 | meta |
| Dragapult_Dusknoir (606/05) | 0.031 | meta |
| N_s_Zoroark (606/16) | 0.030 | meta |
| Alakazam_Dudunsparce (584/09) | 0.027 | meta |
| Dragapult_Blaziken (606/01) | 0.024 | meta |
| Dragapult_Dudunsparce (606/23) | 0.024 | meta |
| Festival_Lead (606/10) | 0.019 | meta |
| Raging_Bolt_Ogerpon (581/36) | 0.016 | meta |
| Hydrapple (584/11) | 0.184 | meta |
| Hydrapple ex / Meganium | 0.051 | elite |
| Hydrapple ex / Meganium | 0.032 | elite |
| Hydrapple ex / Meganium | 0.034 | elite |
| Hydrapple ex / Meganium | 0.033 | elite |
| Dragapult ex / Dudunsparce | 0.144 | elite |
| Hydrapple ex / Meganium | 0.224 | elite |

## Ranking (final evaluation)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 3 (scratch) | 56.7% | ±6.1 | 65.6% ±4.7 | 0.523 | 1280 |  |
| 2 | Hydrapple ex / Meganium | human | 2 (human) | 54.1% | ±21.8 | 61.3% ±4.8 | 0.499 | 1280 |  |
| 3 | Hydrapple ex / Meganium | human | 3 (scratch) | 54.2% | ±4.8 | 59.4% ±4.8 | 0.499 | 1280 |  |
| 4 | Hydrapple (584/22) | human seed | 2 (human) | 52.7% | ±4.3 | 60.9% ±4.8 | 0.482 | 1024 |  |
| 5 | Hydrapple ex / Meganium | human | 2 (human) | 52.6% | ±4.8 | 59.9% ±4.8 | 0.480 | 1280 |  |
| 6 | Hydrapple ex / Meganium | human | 3 (scratch) | 51.9% | ±4.7 | 59.0% ±4.8 | 0.467 | 1280 |  |
| 7 | Hydrapple ex / Meganium | human | 2 (human) | 51.3% | ±4.3 | 60.9% ±4.8 | 0.467 | 1024 |  |
| 8 | Dragapult ex / Dudunsparce | human | 0 (human) | 51.5% | ±14.3 | 61.0% ±4.8 | 0.465 | 1280 |  |
| 9 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 51.1% | ±4.3 | 59.9% ±4.8 | 0.461 | 1024 |  |
| 10 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 50.4% | ±4.3 | 56.7% ±4.8 | 0.452 | 1024 |  |
| 11 | Dragapult_Dudunsparce (584/05) | human seed | 4 (human) | 50.5% | ±4.3 | 58.8% ±4.8 | 0.448 | 1024 |  |
| 12 | Dragapult (606/11) | human seed | 0 (human) | 49.7% | ±4.3 | 57.3% ±4.8 | 0.445 | 1024 |  |
| 13 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 49.1% | ±4.3 | 58.5% ±4.8 | 0.441 | 1024 |  |
| 14 | Hydrapple ex / Meganium | human | 3 (scratch) | 47.6% | ±4.2 | 54.8% ±4.8 | 0.426 | 1024 |  |
| 15 | Alakazam_Dudunsparce (584/64) | human seed | 0 (human) | 47.5% | ±4.2 | 46.4% ±4.5 | 0.416 | 1024 |  |
| 16 | Dragapult_Blaziken (606/06) | human seed | 2 (human) | 46.9% | ±4.2 | 52.3% ±4.6 | 0.410 | 1024 |  |
| 17 | Dragapult ex / Dudunsparce ex | human | 4 (human) | 46.2% | ±4.3 | 50.5% ±4.7 | 0.410 | 1024 |  |
| 18 | Dragapult_Dusknoir (606/12) | human seed | 4 (human) | 43.4% | ±4.2 | 48.1% ±4.6 | 0.385 | 1024 |  |
| 19 | Hydrapple ex / Meganium | human | 3 (scratch) | 44.0% | ±4.2 | 49.6% ±4.7 | 0.376 | 1024 |  |
| 20 | Basic_Box (584/19) | human seed | 2 (human) | 44.1% | ±4.1 | 55.4% ±4.8 | 0.363 | 1024 |  |
| 21 | Dragapult ex / Dudunsparce | human | 0 (human) | 41.1% | ±4.1 | 47.1% ±4.9 | 0.363 | 1024 |  |
| 22 | Mega_Rayquaza (569/17) | human seed | 4 (human) | 37.0% | ±3.9 | 50.1% ±4.8 | 0.304 | 1024 |  |
| 23 | Banette / Dudunsparce | human | 6 (human) | 36.9% | ±3.9 | 46.4% ±4.9 | 0.284 | 1024 |  |
| 24 | Dhelmise (584/12) | human seed | 6 (human) | 37.8% | ±3.7 | 50.6% ±4.8 | 0.281 | 1024 |  |
| 25 | Festival_Lead (606/28) | human seed | 6 (human) | 34.7% | ±4.0 | 37.5% ±4.4 | 0.280 | 1024 |  |
| 26 | Raging_Bolt_Ogerpon (569/07) | human seed | 0 (human) | 30.8% | ±3.6 | 47.2% ±4.8 | 0.228 | 1024 |  |
| 27 | N_s_Zoroark (606/26) | human seed | 6 (human) | 10.4% | ±2.3 | 15.8% ±3.3 | 0.074 | 1024 |  |

## Best built deck vs its seed decks (same opponents, same seeds)

| seed | why | field | built | seed | diff | 95% CI | significant |
|---|---|---|---|---|---|---|---|
| Hydrapple (584/22) | ancestor seed | evolved field | 56.7% | 52.7% | +4.0 | ±7.5 | no |
| Hydrapple (584/22) | ancestor seed | meta only | 65.6% | 60.9% | +4.8 | ±6.7 | no |

Built decks by origin: {'human': 15}

### 1. Hydrapple ex / Meganium  (human, island 3)

win 56.7% ±6.1; {'type_name': 'Grass', 'energy': 15, 'pokemon': 20, 'trainers': 25, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Dragapult (606/03) 59%, Basic_Box (606/21) 80%, Dragapult_Dusknoir (606/ 64%, N_s_Zoroark (606/16) 82%, Alakazam_Dudunsparce (58 52%, Dragapult_Blaziken (606/ 68%, Dragapult_Dudunsparce (6 74%, Festival_Lead (606/10) 65%, Raging_Bolt_Ogerpon (581 73%, Hydrapple (584/11) 50%, Hydrapple ex / Meganium 50%, Hydrapple ex / Meganium 55%, Hydrapple ex / Meganium 53%, Hydrapple ex / Meganium 42%, Dragapult ex / Dudunspar 57%, Hydrapple ex / Meganium 53%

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
# Trainer (25)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
3 Night Stretcher
1 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
2 Basic Grass Energy
13 Grass Energy
```

### 2. Hydrapple ex / Meganium  (human, island 2)

win 54.1% ±21.8; {'type_name': 'Grass', 'energy': 13, 'pokemon': 21, 'trainers': 26, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Dragapult (606/03) 55%, Basic_Box (606/21) 73%, Dragapult_Dusknoir (606/ 64%, N_s_Zoroark (606/16) 83%, Alakazam_Dudunsparce (58 47%, Dragapult_Blaziken (606/ 62%, Dragapult_Dudunsparce (6 62%, Festival_Lead (606/10) 61%, Raging_Bolt_Ogerpon (581 71%, Hydrapple (584/11) 47%, Hydrapple ex / Meganium 47%, Hydrapple ex / Meganium 58%, Hydrapple ex / Meganium 55%, Hydrapple ex / Meganium 43%, Dragapult ex / Dudunspar 56%, Hydrapple ex / Meganium 50%

```
# Pokemon (21)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
1 Pawniard [me2pt5-146]
4 Teal Mask Ogerpon ex
# Trainer (26)
2 Boss's Orders
1 Briar
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (13)
13 Grass Energy
```

### 3. Hydrapple ex / Meganium  (human, island 3)

win 54.2% ±4.8; {'type_name': 'Grass', 'energy': 13, 'pokemon': 21, 'trainers': 26, 'rule_box': 9, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Dragapult (606/03) 50%, Basic_Box (606/21) 71%, Dragapult_Dusknoir (606/ 62%, N_s_Zoroark (606/16) 83%, Alakazam_Dudunsparce (58 55%, Dragapult_Blaziken (606/ 53%, Dragapult_Dudunsparce (6 64%, Festival_Lead (606/10) 52%, Raging_Bolt_Ogerpon (581 80%, Hydrapple (584/11) 44%, Hydrapple ex / Meganium 58%, Hydrapple ex / Meganium 54%, Hydrapple ex / Meganium 48%, Hydrapple ex / Meganium 50%, Dragapult ex / Dudunspar 52%, Hydrapple ex / Meganium 57%

```
# Pokemon (21)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
1 Sandy Shocks
4 Teal Mask Ogerpon ex
# Trainer (26)
2 Boss's Orders
1 Briar
4 Bug Catching Set
1 Dawn
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
3 Night Stretcher
1 Poké Pad
3 Ultra Ball
1 Unfair Stamp
# Energy (13)
13 Grass Energy
```

### 5. Hydrapple ex / Meganium  (human, island 2)

win 52.6% ±4.8; {'type_name': 'Grass', 'energy': 15, 'pokemon': 21, 'trainers': 24, 'rule_box': 9, 'stage2': 3}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17], 1 Taillow

per opponent: Dragapult (606/03) 53%, Basic_Box (606/21) 68%, Dragapult_Dusknoir (606/ 56%, N_s_Zoroark (606/16) 91%, Alakazam_Dudunsparce (58 52%, Dragapult_Blaziken (606/ 59%, Dragapult_Dudunsparce (6 48%, Festival_Lead (606/10) 62%, Raging_Bolt_Ogerpon (581 77%, Hydrapple (584/11) 48%, Hydrapple ex / Meganium 47%, Hydrapple ex / Meganium 55%, Hydrapple ex / Meganium 50%, Hydrapple ex / Meganium 52%, Dragapult ex / Dudunspar 55%, Hydrapple ex / Meganium 45%

```
# Pokemon (21)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
1 Meganium [me1-10]
2 Meowth ex
1 Pawniard [me2pt5-146]
1 Taillow
4 Teal Mask Ogerpon ex
# Trainer (24)
2 Boss's Orders
4 Bug Catching Set
1 Dawn
3 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
3 Ultra Ball
1 Unfair Stamp
# Energy (15)
2 Basic Grass Energy
13 Grass Energy
```

### 6. Hydrapple ex / Meganium  (human, island 3)

win 51.9% ±4.7; {'type_name': 'Grass', 'energy': 17, 'pokemon': 18, 'trainers': 25, 'rule_box': 7, 'stage2': 4}; human ancestors: Hydrapple (584/22)

key cards: 4 Teal Mask Ogerpon ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17], 1 Meowth ex

per opponent: Dragapult (606/03) 47%, Basic_Box (606/21) 68%, Dragapult_Dusknoir (606/ 59%, N_s_Zoroark (606/16) 86%, Alakazam_Dudunsparce (58 52%, Dragapult_Blaziken (606/ 59%, Dragapult_Dudunsparce (6 71%, Festival_Lead (606/10) 53%, Raging_Bolt_Ogerpon (581 77%, Hydrapple (584/11) 50%, Hydrapple ex / Meganium 45%, Hydrapple ex / Meganium 50%, Hydrapple ex / Meganium 45%, Hydrapple ex / Meganium 46%, Dragapult ex / Dudunspar 61%, Hydrapple ex / Meganium 42%

```
# Pokemon (18)
2 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
2 Hydrapple ex
2 Meganium [me1-10]
1 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (25)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
3 Night Stretcher
1 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (17)
3 Basic Grass Energy
14 Grass Energy
```
