# Deck builder report: smoke

- pilot: `py\python\train\runs\long\best.pt` (update 100), raw policy both seats for screening/final; verification `search:CKPT,mode=is,sims=16,leaves=4,batch=384`
- search: 15 generations, 17.6 min, 50,096 games, 398 decks evaluated
- archive cells per island: 0 (human) 14, 1 (scratch) 15, 2 (human) 10, 3 (scratch) 15
- objective (search): weighted mean - 0.5 * weighted std over field matchups; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)

## Field (frozen for the final evaluation)

| deck | weight | kind |
|---|---|---|
| Dragapult (606/03) | 0.257 | meta |
| Dragapult_Dusknoir (606/05) | 0.054 | meta |
| N_s_Zoroark (606/16) | 0.045 | meta |
| Basic_Box (584/19) | 0.037 | meta |
| Alakazam_Dudunsparce (584/09) | 0.035 | meta |
| Dragapult_Blaziken (606/01) | 0.034 | meta |
| Dragapult ex / Dusknoir | 0.064 | elite |
| Dragapult ex / Dudunsparce | 0.483 | elite |

## Ranking (final evaluation)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Dragapult ex / Dusclops | human | 0 (human) | 57.6% | ±7.6 | 56.2% ±7.2 | 0.517 | 384 | 45.2% ±25.9 (n=32) |
| 2 | Dragapult ex / Dudunsparce | human | 0 (human) | 55.0% | ±7.8 | 56.4% ±7.3 | 0.499 | 384 |  |
| 3 | Dragapult_Blaziken (606/06) | human seed | 2 (human) | 54.5% | ±7.8 | 55.6% ±7.2 | 0.492 | 384 | 47.0% ±25.8 (n=32) |
| 4 | Dragapult ex / Dusclops | human | 3 (scratch) | 54.6% | ±7.8 | 62.4% ±7.1 | 0.488 | 384 |  |
| 5 | Alakazam_Dudunsparce (584/64) | human seed | 0 (human) | 51.4% | ±7.8 | 54.0% ±7.3 | 0.473 | 384 |  |
| 6 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 52.0% | ±7.7 | 61.2% ±7.1 | 0.451 | 384 |  |
| 7 | Dragapult ex / Chandelure | human | 1 (scratch) | 50.8% | ±7.7 | 59.6% ±7.2 | 0.447 | 384 |  |
| 8 | Dragapult (606/11) | human seed | 0 (human) | 49.9% | ±7.8 | 58.6% ±7.2 | 0.437 | 384 |  |
| 9 | Dragapult_Dusknoir (606/12) | human seed | 2 (human) | 48.7% | ±7.8 | 55.5% ±7.3 | 0.430 | 384 |  |
| 10 | Dragapult ex / Chandelure | human | 1 (scratch) | 48.4% | ±7.8 | 50.5% ±7.1 | 0.427 | 384 |  |
| 11 | Dragapult ex / Mega Charizard X ex | human | 3 (scratch) | 45.6% | ±7.7 | 52.1% ±7.2 | 0.393 | 384 |  |
| 12 | Dragapult ex / Dudunsparce | human | 0 (human) | 42.1% | ±7.1 | 57.8% ±7.2 | 0.329 | 384 |  |
| 13 | Basic_Box (584/35) | human seed | 2 (human) | 38.8% | ±7.5 | 41.9% ±6.7 | 0.327 | 384 |  |
| 14 | N_s_Zoroark (606/26) | human seed | 0 (human) | 9.3% | ±3.7 | 16.0% ±4.9 | 0.043 | 384 |  |

## Best built deck vs its seed decks (same opponents, same seeds)

| seed | why | field | built | seed | diff | 95% CI | significant |
|---|---|---|---|---|---|---|---|
| Dragapult_Dusknoir (606/12) | ancestor seed | evolved field | 57.6% | 48.7% | +9.0 | ±10.9 | no |
| Dragapult_Dusknoir (606/12) | ancestor seed | meta only | 56.2% | 55.5% | +0.6 | ±10.2 | no |
| Dragapult_Blaziken (606/06) | best seed overall | evolved field | 57.6% | 54.5% | +3.2 | ±10.9 | no |
| Dragapult_Blaziken (606/06) | best seed overall | meta only | 56.2% | 55.6% | +0.6 | ±10.2 | no |

Built decks by origin: {'human': 8}

### 1. Dragapult ex / Dusclops  (human, island 0)

win 57.6% ±7.6; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 21, 'trainers': 30, 'rule_box': 6, 'stage2': 4}; human ancestors: Dragapult_Dusknoir (606/12)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 2 Duskull, 2 Dusclops, 1 Patrat [me4-70], 1 Moltres [me2-14], 1 Meowth ex

per opponent: Dragapult (606/03) 43%, Dragapult_Dusknoir (606/ 58%, N_s_Zoroark (606/16) 96%, Basic_Box (584/19) 66%, Alakazam_Dudunsparce (58 50%, Dragapult_Blaziken (606/ 66%, Dragapult ex / Dusknoir 51%, Dragapult ex / Dudunspar 62%

```
# Pokemon (21)
1 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
2 Dusclops
2 Duskull
1 Fezandipiti ex
1 Mega Charizard X ex [me2-13]
1 Meowth ex
1 Moltres [me2-14]
1 Patrat [me4-70]
# Trainer (30)
3 Boss's Orders
4 Buddy-Buddy Poffin
1 Crispin
1 Dawn
1 Deluxe Bomb
1 Judge
4 Lillie's Determination
4 Night Stretcher
4 Poké Pad
2 Rosa's Encouragement
1 Team Rocket's Watchtower
4 Ultra Ball
# Energy (9)
2 Basic Psychic Energy [sv3pt5-207]
4 Fire Energy
3 Psychic Energy
```

### 2. Dragapult ex / Dudunsparce  (human, island 0)

win 55.0% ±7.8; {'type_name': 'Psychic', 'energy': 10, 'pokemon': 21, 'trainers': 29, 'rule_box': 5, 'stage2': 4}; human ancestors: Dragapult (606/11)

key cards: 4 Drakloak, 4 Dragapult ex, 3 Dreepy, 2 Munkidori, 2 Jynx [sv6-46], 1 Rockruff [sv9-84], 1 Pawmi [sv7-56], 1 Meowth ex

per opponent: Dragapult (606/03) 50%, Dragapult_Dusknoir (606/ 51%, N_s_Zoroark (606/16) 98%, Basic_Box (584/19) 62%, Alakazam_Dudunsparce (58 46%, Dragapult_Blaziken (606/ 48%, Dragapult ex / Dusknoir 45%, Dragapult ex / Dudunspar 56%

```
# Pokemon (21)
4 Dragapult ex
4 Drakloak
3 Dreepy
1 Dudunsparce
1 Dunsparce [sv9-120]
2 Jynx [sv6-46]
1 Litleo [sv8pt5-15]
1 Meowth ex
2 Munkidori
1 Pawmi [sv7-56]
1 Rockruff [sv9-84]
# Trainer (29)
4 Buddy-Buddy Poffin
3 Crispin
3 Crushing Hammer [me3-71]
1 Judge
4 Lillie's Determination
1 Max Rod
3 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Special Red Card
3 Ultra Ball
# Energy (10)
1 Basic Fire Energy
3 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 4. Dragapult ex / Dusclops  (human, island 3)

win 54.6% ±7.8; {'type_name': 'Psychic', 'energy': 10, 'pokemon': 20, 'trainers': 30, 'rule_box': 6, 'stage2': 4}; human ancestors: Dragapult_Dusknoir (606/12)

key cards: 4 Drakloak, 3 Dreepy, 3 Dragapult ex, 2 Duskull, 2 Dusclops, 1 Patrat [me4-70], 1 Moltres [me2-14], 1 Meowth ex

per opponent: Dragapult (606/03) 62%, Dragapult_Dusknoir (606/ 44%, N_s_Zoroark (606/16) 96%, Basic_Box (584/19) 73%, Alakazam_Dudunsparce (58 50%, Dragapult_Blaziken (606/ 50%, Dragapult ex / Dusknoir 49%, Dragapult ex / Dudunspar 48%

```
# Pokemon (20)
1 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
3 Dreepy
2 Dusclops
2 Duskull
1 Fezandipiti ex
1 Mega Charizard X ex [me2-13]
1 Meowth ex
1 Moltres [me2-14]
1 Patrat [me4-70]
# Trainer (30)
3 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
1 Dawn
1 Deluxe Bomb
1 Judge
4 Lillie's Determination
4 Night Stretcher
4 Poké Pad
2 Team Rocket's Watchtower
4 Ultra Ball
# Energy (10)
1 Basic Fire Energy
3 Basic Psychic Energy [sv3pt5-207]
3 Fire Energy
3 Psychic Energy
```

### 6. Dragapult ex / Dudunsparce  (human, island 1)

win 52.0% ±7.7; {'type_name': 'Psychic', 'energy': 13, 'pokemon': 19, 'trainers': 28, 'rule_box': 5, 'stage2': 4}; human ancestors: Dragapult (606/11)

key cards: 4 Dreepy, 4 Drakloak, 4 Dragapult ex, 2 Munkidori, 1 Pawmi [sv7-56], 1 Meowth ex, 1 Litleo [sv8pt5-15], 1 Dunsparce [sv9-120]

per opponent: Dragapult (606/03) 60%, Dragapult_Dusknoir (606/ 38%, N_s_Zoroark (606/16) 98%, Basic_Box (584/19) 62%, Alakazam_Dudunsparce (58 68%, Dragapult_Blaziken (606/ 48%, Dragapult ex / Dusknoir 62%, Dragapult ex / Dudunspar 42%

```
# Pokemon (19)
4 Dragapult ex
4 Drakloak
4 Dreepy
1 Dudunsparce
1 Dunsparce [sv9-120]
1 Litleo [sv8pt5-15]
1 Meowth ex
2 Munkidori
1 Pawmi [sv7-56]
# Trainer (28)
4 Buddy-Buddy Poffin
2 Crispin
3 Crushing Hammer [me3-71]
1 Judge
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Rosa's Encouragement
1 Special Red Card
2 Ultra Ball
1 Unfair Stamp
# Energy (13)
2 Basic Fire Energy
3 Basic Psychic Energy [sv3pt5-207]
2 Darkness Energy
3 Fire Energy
3 Psychic Energy
```
