# Deck builder report: smoke

- pilot: `py\python\train\runs\long\best.pt` (update 100), raw policy both seats for screening/final; verification `search:CKPT,mode=is,sims=16,leaves=4,batch=384`
- search: 18 generations, 17.3 min, 41,982 games, 614 decks evaluated
- archive cells per island: 0 (human) 20, 1 (scratch) 17, 2 (human) 17, 3 (scratch) 23
- objective (search): weighted mean - 0.5 * weighted std over field matchups; final numbers on fresh seeds, 95% intervals (normal approx. over the field weights)

## Field (frozen for the final evaluation)

| deck | weight | kind |
|---|---|---|
| Dragapult (606/03) | 0.256 | meta |
| Dragapult_Dusknoir (606/05) | 0.050 | meta |
| N_s_Zoroark (606/16) | 0.040 | meta |
| Basic_Box (584/19) | 0.033 | meta |
| Alakazam_Dudunsparce (584/09) | 0.084 | meta |
| Dragapult_Blaziken (606/01) | 0.030 | meta |
| Dragapult ex / Dudunsparce | 0.169 | elite |
| Dragapult ex / Dusknoir | 0.244 | elite |
| Dragapult ex / Dusknoir | 0.103 | elite |

## Ranking (final evaluation)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | score | games | search-verified |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Dragapult_Blaziken (606/06) | human seed | 2 (human) | 62.1% | ±5.5 | 54.8% ±7.2 | 0.549 | 432 | 63.4% ±19.2 (n=36) |
| 2 | Dragapult_Dusknoir (606/12) | human seed | 2 (human) | 57.1% | ±5.8 | 58.0% ±7.3 | 0.524 | 432 |  |
| 3 | Dragapult (606/11) | human seed | 0 (human) | 56.9% | ±5.8 | 59.1% ±7.3 | 0.521 | 432 |  |
| 4 | Dragapult ex / Dudunsparce | human | 1 (scratch) | 56.7% | ±5.8 | 58.1% ±7.2 | 0.514 | 432 | 56.1% ±19.4 (n=36) |
| 5 | Alakazam_Dudunsparce (584/64) | human seed | 0 (human) | 52.4% | ±5.9 | 54.0% ±7.4 | 0.489 | 432 |  |
| 6 | Dragapult ex / Dusknoir | human | 2 (human) | 49.8% | ±5.9 | 53.8% ±7.3 | 0.450 | 432 |  |
| 7 | Dragapult ex / Dudunsparce | human | 0 (human) | 50.0% | ±5.9 | 53.9% ±7.3 | 0.448 | 432 |  |
| 8 | Dragapult ex / Dusknoir | human | 0 (human) | 49.1% | ±11.5 | 51.8% ±7.3 | 0.444 | 384 |  |
| 9 | Basic_Box (584/35) | human seed | 2 (human) | 45.9% | ±5.8 | 46.8% ±7.0 | 0.399 | 432 |  |
| 10 | Dragapult ex / Dusknoir | human | 3 (scratch) | 45.4% | ±5.8 | 47.2% ±7.0 | 0.394 | 432 |  |
| 11 | N_s_Zoroark (606/26) | human seed | 0 (human) | 10.5% | ±3.3 | 12.2% ±4.2 | 0.066 | 432 |  |

## Best built deck vs its seed decks (same opponents, same seeds)

| seed | why | field | built | seed | diff | 95% CI | significant |
|---|---|---|---|---|---|---|---|
| Dragapult (606/11) | ancestor seed | evolved field | 56.7% | 56.9% | -0.2 | ±8.3 | no |
| Dragapult (606/11) | ancestor seed | meta only | 58.1% | 59.1% | -1.1 | ±10.2 | no |
| Dragapult_Blaziken (606/06) | best seed overall | evolved field | 56.7% | 62.1% | -5.4 | ±8.0 | no |
| Dragapult_Blaziken (606/06) | best seed overall | meta only | 58.1% | 54.8% | +3.3 | ±10.2 | no |

Built decks by origin: {'human': 5}

### 4. Dragapult ex / Dudunsparce  (human, island 1)

win 56.7% ±5.8; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 23, 'trainers': 28, 'rule_box': 8, 'stage2': 4}; human ancestors: Dragapult (606/11)

key cards: 4 Dreepy, 4 Drakloak, 4 Dragapult ex, 2 Fezandipiti ex, 2 Dudunsparce, 2 Budew [me2pt5-16], 1 Munkidori, 1 Meowth ex

per opponent: Dragapult (606/03) 52%, Dragapult_Dusknoir (606/ 43%, N_s_Zoroark (606/16) 98%, Basic_Box (584/19) 70%, Alakazam_Dudunsparce (58 66%, Dragapult_Blaziken (606/ 40%, Dragapult ex / Dudunspar 58%, Dragapult ex / Dusknoir 52%, Dragapult ex / Dusknoir 61%

```
# Pokemon (23)
1 Bloodmoon Ursaluna ex
2 Budew [me2pt5-16]
4 Dragapult ex
4 Drakloak
4 Dreepy
2 Dudunsparce
1 Dunsparce [sv9-120]
1 Electabuzz [sv5-53]
2 Fezandipiti ex
1 Meowth ex
1 Munkidori
# Trainer (28)
2 Boss's Orders
3 Buddy-Buddy Poffin
1 Ciphermaniac's Codebreaking
3 Crispin
4 Crushing Hammer [me3-71]
4 Lillie's Determination
2 Night Stretcher
3 Poké Pad
1 Risky Ruins
1 Special Red Card
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
2 Basic Psychic Energy [sv3pt5-207]
1 Darkness Energy
3 Fire Energy
3 Psychic Energy
```

### 6. Dragapult ex / Dusknoir  (human, island 2)

win 49.8% ±5.9; {'type_name': 'Psychic', 'energy': 9, 'pokemon': 23, 'trainers': 28, 'rule_box': 5, 'stage2': 4}; human ancestors: Dragapult_Dusknoir (606/12)

key cards: 4 Dreepy, 4 Drakloak, 3 Dragapult ex, 2 Dusclops, 2 Budew [me2pt5-16], 1 Victini [me55-13], 1 Shedinja, 1 Patrat [me4-70]

per opponent: Dragapult (606/03) 46%, Dragapult_Dusknoir (606/ 48%, N_s_Zoroark (606/16) 92%, Basic_Box (584/19) 61%, Alakazam_Dudunsparce (58 57%, Dragapult_Blaziken (606/ 42%, Dragapult ex / Dudunspar 44%, Dragapult ex / Dusknoir 48%, Dragapult ex / Dusknoir 50%

```
# Pokemon (23)
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
2 Dusclops
1 Dusknoir
1 Duskull
1 Fezandipiti ex
1 Meowth ex
1 Moltres [me2-14]
1 Patrat [me4-70]
1 Shedinja
1 Victini [me55-13]
# Trainer (28)
1 Antique Skull Fossil
3 Boss's Orders
4 Buddy-Buddy Poffin
1 Caretaker
2 Crispin
2 Judge
2 Lillie's Determination
3 Night Stretcher
4 Poké Pad
1 Rosa's Encouragement
1 Special Red Card
3 Ultra Ball
1 Unfair Stamp
# Energy (9)
2 Basic Fire Energy
3 Fire Energy
4 Psychic Energy
```
