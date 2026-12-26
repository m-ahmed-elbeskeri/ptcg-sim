# Deck builder report: vast_next2_u5047_r0

- builder pilot: `py/python/train/runs/vast_next2/day_snapshot.pt` (update 5047), raw policy both seats for search / final screening
- verification: off
- search: 10 generations, 40.9 min, 1,054,760 games, 2157 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.015 x dead copies

> **Meta check flagged Crustle, Slowking** (the pilot misjudges them). They are NOT excluded: they stay in the field at their real online share (7.9% of the verification field). Win rates against them are unreliable; see the per-archetype columns below.

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00); Mega_Rayquaza (online-6aea3ff/00) |
| elite: Talonflame ex / Mega Kangaskhan ex | 0.0% | 11.2% | Talonflame ex / Mega Kangaskhan ex; Talonflame ex / Mega Kangaskhan ex |
| elite: Hydrapple ex / Meganium | 0.0% | 9.2% | Hydrapple ex / Meganium; Hydrapple ex / Meganium |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01); Dragapult (online-6aea6ad/00) |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00); Basic_Box (online-6ae901a/00) |
| Slowking (flagged) | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00); Slowking (online-6aea6ad/00) |
| elite: Crustle / Mega Kangaskhan ex | 0.0% | 4.6% | Crustle / Mega Kangaskhan ex; Crustle / Mega Kangaskhan ex |
| Ogerpon_Meganium_Hydrapple | 3.9% | 4.2% | Ogerpon_Meganium_Hydrapple (online-6aea285/00); Ogerpon_Meganium_Hydrapple (online-6aea3ff/00); Ogerpon_Meganium_Hydrapple (online-6ae901a/01) |
| Alakazam_Dudunsparce | 3.8% | 4.1% | Alakazam_Dudunsparce (online-6aea285/00); Alakazam_Dudunsparce (online-6ae901a/00); Alakazam_Dudunsparce (online-6aea6ad/00) |
| Talonflame_Dusknoir | 3.2% | 3.4% | Talonflame_Dusknoir (online-6aea285/00); Talonflame_Dusknoir (online-6ae901a/00); Talonflame_Dusknoir (online-6aea6ad/00) |
| Dhelmise | 3.0% | 3.3% | Dhelmise (online-6aea285/00); Dhelmise (online-6ae901a/00); Dhelmise (online-6aea6ad/00) |
| N_s_Zoroark | 2.8% | 3.1% | N_s_Zoroark (online-6aea285/00); N_s_Zoroark (online-6ae901a/00); N_s_Zoroark (online-6aea6ad/00) |
| Dragapult_Dudunsparce | 2.8% | 3.0% | Dragapult_Dudunsparce (online-6aea285/00); Dragapult_Dudunsparce (online-6ae901a/00); Dragapult_Dudunsparce (online-6a87237/04) |
| Lopunny_Dudunsparce | 2.6% | 2.9% | Lopunny_Dudunsparce (online-6aea285/00); Lopunny_Dudunsparce (online-6a87237/06); Lopunny_Dudunsparce (online-6aea6ad/05) |
| Crustle (flagged) | 2.4% | 2.5% | Crustle (online-6aea285/00); Crustle (online-6aea6ad/00); Crustle (584/04) |
| Mega_Excadrill | 2.4% | 2.5% | Mega_Excadrill (online-6ae901a/00); Mega_Excadrill (online-6af06b6/00); Mega_Excadrill (580/05) |
| Mega_Lucario | 2.3% | 2.4% | Mega_Lucario (online-6aea285/00); Mega_Lucario (online-6a87237/03); Mega_Lucario (online-6af1132/02) |
| Festival_Lead | 1.9% | 2.1% | Festival_Lead (online-6aea6ad/00); Festival_Lead (online-6aea3ff/00); Festival_Lead (579/03) |
| Dragapult_Blaziken | 1.8% | 2.0% | Dragapult_Blaziken (606/01); Dragapult_Blaziken (online-6aea285/00); Dragapult_Blaziken (online-6ae901a/00) |
| Greninja | 1.7% | 1.8% | Greninja (online-6aea285/00); Greninja (online-6ae901a/00); Greninja (online-6af06b6/00) |
| Rocket_s_Honchkrow | 1.7% | 1.8% | Rocket_s_Honchkrow (online-6aea285/00); Rocket_s_Honchkrow (online-6af06b6/00); Rocket_s_Honchkrow (584/02) |
| Sharpedo_Toxtricity | 1.6% | 1.7% | Sharpedo_Toxtricity (online-6aea285/00); Sharpedo_Toxtricity (online-6ae901a/00); Sharpedo_Toxtricity (581/03) |

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Rayquaza (online-6aea3ff/00) | human seed | 0 (human) | 65.1% | ±1.4 | 68.7% ±1.4 | 5568 |  |  |
| 2 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 64.2% | ±1.4 | 68.7% ±1.5 | 5568 |  |  |
| 3 | Crustle / Mega Kangaskhan ex | human | 7 (scratch) | 64.2% | ±1.2 | 69.0% ±1.1 | 5568 |  |  |
| 4 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 64.0% | ±1.9 | 67.8% ±1.8 | 4032 |  |  |
| 5 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 63.8% | ±1.4 | 67.9% ±1.4 | 5568 |  |  |
| 6 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 63.7% | ±1.5 | 68.4% ±1.4 | 4032 |  |  |
| 7 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 63.5% | ±1.2 | 68.4% ±1.2 | 5568 |  |  |
| 8 | Crustle (584/04) | human seed | 6 (human) | 62.8% | ±1.1 | 68.0% ±1.1 | 5568 |  |  |
| 9 | Talonflame ex / Mega Kangaskhan ex | human | 1 (scratch) | 62.8% | ±1.3 | 66.7% ±1.5 | 5568 |  |  |
| 10 | Hydrapple ex / Meganium | human | 0 (human) | 62.4% | ±1.3 | 66.5% ±1.5 | 5568 |  |  |
| 11 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 62.4% | ±1.9 | 66.1% ±1.8 | 4032 |  |  |
| 12 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 62.3% | ±1.9 | 65.6% ±1.8 | 4032 |  |  |
| 13 | Talonflame ex / Mega Kangaskhan ex | human | 1 (scratch) | 62.2% | ±1.9 | 65.7% ±1.8 | 4032 |  |  |
| 14 | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 61.5% | ±1.5 | 65.7% ±1.5 | 5568 |  |  |
| 15 | Hydrapple ex / Meganium | human | 0 (human) | 60.9% | ±1.5 | 66.5% ±1.5 | 5568 |  |  |
| 16 | Ogerpon_Meganium_Hydrapple (online-6aea285/00) | meta list | -1 (meta) | 60.5% | ±1.5 | 64.7% ±1.5 | 5568 |  |  |
| 17 | Talonflame ex / Mega Kangaskhan ex | human | 1 (scratch) | 60.5% | ±2.0 | 63.1% ±1.8 | 4032 |  |  |
| 18 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 58.7% | ±1.9 | 62.6% ±1.8 | 4032 |  |  |
| 19 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 56.6% | ±1.9 | 61.9% ±1.8 | 4032 |  |  |
| 20 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 56.2% | ±1.9 | 60.9% ±1.8 | 4032 |  |  |
| 21 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 55.9% | ±1.9 | 59.9% ±1.8 | 4032 |  |  |
| 22 | Talonflame_Dusknoir (online-6aea6ad/00) | human seed | 4 (human) | 55.3% | ±1.5 | 58.3% ±1.6 | 5568 |  |  |
| 23 | Alakazam_Dudunsparce (online-6aea285/00) | meta list | -1 (meta) | 54.5% | ±1.4 | 57.8% ±1.4 | 5568 |  |  |
| 24 | Dhelmise (online-6aea6ad/00) | human seed | 6 (human) | 53.8% | ±1.4 | 59.8% ±1.5 | 5568 |  |  |
| 25 | Alakazam / Dudunsparce | human | 3 (scratch) | 53.3% | ±1.8 | 58.1% ±1.7 | 4032 |  |  |
| 26 | Mega Lopunny ex / Mega Froslass ex | human | 4 (human) | 52.5% | ±1.9 | 55.6% ±1.8 | 4032 |  | thin line 1 Dunsparce -> 2 Dudunsparce |
| 27 | Lopunny_Dudunsparce (online-6aea6ad/05) | human seed | 4 (human) | 52.1% | ±1.5 | 55.9% ±1.5 | 5568 |  |  |
| 28 | Alakazam_Dudunsparce (online-6aea6ad/00) | human seed | 2 (human) | 50.2% | ±1.4 | 55.0% ±1.4 | 5568 |  |  |
| 29 | Dhelmise (online-6aea285/00) | meta list | -1 (meta) | 44.8% | ±1.3 | 50.9% ±1.3 | 5568 |  |  |
| 30 | Talonflame_Dusknoir (online-6aea285/00) | meta list | -1 (meta) | 39.1% | ±1.5 | 42.4% ±1.5 | 5568 |  |  |
| 31 | Basic_Box (online-6ae901a/00) | human seed | 4 (human) | 38.3% | ±1.4 | 43.1% ±1.5 | 5568 |  |  |
| 32 | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 2 (human) | 37.8% | ±1.5 | 41.5% ±1.6 | 5568 |  |  |
| 33 | Basic_Box (582/01) | meta list | -1 (meta) | 36.9% | ±1.4 | 41.1% ±1.5 | 5568 |  |  |
| 34 | N_s_Zoroark (online-6aea6ad/00) | human seed | 0 (human) | 35.8% | ±1.4 | 40.9% ±1.5 | 5568 |  |  |
| 35 | Dragapult (online-6aea6ad/00) | human seed | 2 (human) | 34.1% | ±1.4 | 38.8% ±1.5 | 5568 |  |  |
| 36 | Dragapult (578/01) | meta list | -1 (meta) | 24.3% | ±1.1 | 29.0% ±1.3 | 5568 |  |  |
| 37 | Slowking (584/01) | meta list | -1 (meta) | 18.8% | ±1.0 | 22.7% ±1.2 | 5568 |  |  |
| 38 | Slowking (online-6aea6ad/00) | human seed | 6 (human) | 14.9% | ±1.0 | 17.9% ±1.1 | 5568 |  |  |

## List sanity: 1 of 38 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Mega Lopunny ex / Mega Froslass ex (#26): thin line 1 Dunsparce -> 2 Dudunsparce

Built decks by origin: {'human': 18}

### 1. Talonflame ex / Mega Kangaskhan ex  (human, island 0)

final win 64.2% ±1.4; {'type_name': 'Fire', 'energy': 15, 'pokemon': 16, 'trainers': 29, 'rule_box': 15, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea3ff/00)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Latias ex, 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Ethan's Ho-Oh ex, 1 Iron Thorns ex, 1 Blitzle [sv8-62]

per opponent: Mega_Rayquaza (online-6a 51%, Mega_Rayquaza (online-6a 52%, Mega_Rayquaza (online-6a 48%, Dragapult (578/01) 89%, Dragapult (581/01) 92%, Dragapult (online-6aea6a 74%, Basic_Box (582/01) 69%, Basic_Box (online-6aea28 64%, Basic_Box (online-6ae901 69%, Slowking (584/01) 93%, Slowking (online-6ae901a 97%, Slowking (online-6aea6ad 95%, Ogerpon_Meganium_Hydrapp 38%, Ogerpon_Meganium_Hydrapp 55%, Ogerpon_Meganium_Hydrapp 41%, Alakazam_Dudunsparce (on 73%, Alakazam_Dudunsparce (on 70%, Alakazam_Dudunsparce (on 77%, Talonflame_Dusknoir (onl 83%, Talonflame_Dusknoir (onl 81%, Talonflame_Dusknoir (onl 48%, Dhelmise (online-6aea285 89%, Dhelmise (online-6ae901a 91%, Dhelmise (online-6aea6ad 66%

```
# Pokemon (16)
1 Blitzle [sv8-62]
2 Ethan's Ho-Oh ex
1 Iron Thorns ex
3 Latias ex
3 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (29)
2 Adventure Lantern
2 Boss's Orders
2 Crispin
4 Cyrano
3 Energy Switch [me1-115]
1 Hero's Cape
1 Iris's Fighting Spirit
2 Judge
4 Legendary Pyroduct
3 Lillie's Determination
1 Switch
4 Ultra Ball
# Energy (15)
10 Basic Fire Energy
5 Basic Lightning Energy
```

### 2. Crustle / Mega Kangaskhan ex  (human, island 7)

final win 64.2% ±1.2; {'type_name': 'Grass', 'energy': 17, 'pokemon': 10, 'trainers': 33, 'rule_box': 4, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Mist Energy, 4 Growing Grass Energy [me3-86], 3 Team Rocket's Petrel

per opponent: Mega_Rayquaza (online-6a 27%, Mega_Rayquaza (online-6a 20%, Mega_Rayquaza (online-6a 18%, Dragapult (578/01) 97%, Dragapult (581/01) 95%, Dragapult (online-6aea6a 96%, Basic_Box (582/01) 98%, Basic_Box (online-6aea28 97%, Basic_Box (online-6ae901 95%, Slowking (584/01) 99%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 99%, Ogerpon_Meganium_Hydrapp 85%, Ogerpon_Meganium_Hydrapp 86%, Ogerpon_Meganium_Hydrapp 80%, Alakazam_Dudunsparce (on 71%, Alakazam_Dudunsparce (on 92%, Alakazam_Dudunsparce (on 93%, Talonflame_Dusknoir (onl 75%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 67%, Dhelmise (online-6aea285 55%, Dhelmise (online-6ae901a 59%, Dhelmise (online-6aea6ad 61%

```
# Pokemon (10)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
4 Mega Kangaskhan ex [me1-104]
# Trainer (33)
3 Boss's Orders
2 Buddy-Buddy Poffin
4 Crispin
2 Eri
1 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
3 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
1 Switch
3 Team Rocket's Petrel
1 Ultra Ball
1 Xerosic's Machinations
# Energy (17)
1 Basic Darkness Energy [sv6pt5-98]
1 Basic Fighting Energy
1 Basic Fire Energy
3 Basic Grass Energy
4 Growing Grass Energy [me3-86]
4 Mist Energy
3 Spiky Energy
```

### 3. Talonflame ex / Mega Kangaskhan ex  (human, island 0)

final win 64.0% ±1.9; {'type_name': 'Fire', 'energy': 14, 'pokemon': 16, 'trainers': 30, 'rule_box': 16, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea3ff/00)

key cards: 4 Mega Kangaskhan ex [me1-104], 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Latias ex, 2 Ethan's Ho-Oh ex, 1 Iron Thorns ex, 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 58%, Mega_Rayquaza (online-6a 38%, Mega_Rayquaza (online-6a 56%, Dragapult (578/01) 94%, Dragapult (581/01) 97%, Dragapult (online-6aea6a 61%, Basic_Box (582/01) 68%, Basic_Box (online-6aea28 71%, Basic_Box (online-6ae901 73%, Slowking (584/01) 92%, Slowking (online-6ae901a 89%, Slowking (online-6aea6ad 95%, Ogerpon_Meganium_Hydrapp 33%, Ogerpon_Meganium_Hydrapp 61%, Ogerpon_Meganium_Hydrapp 36%, Alakazam_Dudunsparce (on 76%, Alakazam_Dudunsparce (on 76%, Alakazam_Dudunsparce (on 76%, Talonflame_Dusknoir (onl 73%, Talonflame_Dusknoir (onl 76%, Talonflame_Dusknoir (onl 58%, Dhelmise (online-6aea285 82%, Dhelmise (online-6ae901a 80%, Dhelmise (online-6aea6ad 55%

```
# Pokemon (16)
2 Ethan's Ho-Oh ex
1 Fezandipiti ex
1 Iron Thorns ex
2 Latias ex
4 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (30)
2 Adventure Lantern
3 Boss's Orders
2 Crispin
4 Cyrano
3 Energy Switch [me1-115]
1 Gravity Mountain
1 Hero's Cape
2 Judge
4 Legendary Pyroduct
2 Lillie's Determination
1 Night Stretcher
1 Switch
4 Ultra Ball
# Energy (14)
9 Basic Fire Energy
5 Basic Lightning Energy
```

### 4. Crustle / Mega Kangaskhan ex  (human, island 6)

final win 63.7% ±1.5; {'type_name': 'Grass', 'energy': 14, 'pokemon': 10, 'trainers': 36, 'rule_box': 4, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Mist Energy, 4 Growing Grass Energy [me3-86]

per opponent: Mega_Rayquaza (online-6a 20%, Mega_Rayquaza (online-6a 21%, Mega_Rayquaza (online-6a 26%, Dragapult (578/01) 94%, Dragapult (581/01) 98%, Dragapult (online-6aea6a 97%, Basic_Box (582/01) 98%, Basic_Box (online-6aea28 97%, Basic_Box (online-6ae901 94%, Slowking (584/01) 98%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 95%, Ogerpon_Meganium_Hydrapp 89%, Ogerpon_Meganium_Hydrapp 77%, Ogerpon_Meganium_Hydrapp 80%, Alakazam_Dudunsparce (on 68%, Alakazam_Dudunsparce (on 97%, Alakazam_Dudunsparce (on 85%, Talonflame_Dusknoir (onl 82%, Talonflame_Dusknoir (onl 65%, Talonflame_Dusknoir (onl 65%, Dhelmise (online-6aea285 52%, Dhelmise (online-6ae901a 62%, Dhelmise (online-6aea6ad 62%

```
# Pokemon (10)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
4 Mega Kangaskhan ex [me1-104]
# Trainer (36)
4 Boss's Orders
2 Buddy-Buddy Poffin
4 Crispin
2 Eri
1 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
2 Pokémon Center Lady
1 Prism Tower
1 Switch
3 Team Rocket's Petrel
1 Ultra Ball
1 Xerosic's Machinations
# Energy (14)
1 Basic Darkness Energy [sv6pt5-98]
1 Basic Fighting Energy
1 Basic Grass Energy
4 Growing Grass Energy [me3-86]
4 Mist Energy
3 Spiky Energy
```

### 5. Crustle / Mega Kangaskhan ex  (human, island 6)

final win 63.5% ±1.2; {'type_name': 'Grass', 'energy': 15, 'pokemon': 10, 'trainers': 35, 'rule_box': 4, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Lillie's Determination, 4 Jumbo Ice Cream [me2-91], 4 Boss's Orders, 4 Mist Energy, 4 Growing Grass Energy [me3-86]

per opponent: Mega_Rayquaza (online-6a 14%, Mega_Rayquaza (online-6a 27%, Mega_Rayquaza (online-6a 23%, Dragapult (578/01) 98%, Dragapult (581/01) 95%, Dragapult (online-6aea6a 98%, Basic_Box (582/01) 95%, Basic_Box (online-6aea28 98%, Basic_Box (online-6ae901 94%, Slowking (584/01) 98%, Slowking (online-6ae901a 97%, Slowking (online-6aea6ad 99%, Ogerpon_Meganium_Hydrapp 78%, Ogerpon_Meganium_Hydrapp 86%, Ogerpon_Meganium_Hydrapp 78%, Alakazam_Dudunsparce (on 72%, Alakazam_Dudunsparce (on 95%, Alakazam_Dudunsparce (on 92%, Talonflame_Dusknoir (onl 70%, Talonflame_Dusknoir (onl 63%, Talonflame_Dusknoir (onl 71%, Dhelmise (online-6aea285 60%, Dhelmise (online-6ae901a 59%, Dhelmise (online-6aea6ad 57%

```
# Pokemon (10)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
4 Mega Kangaskhan ex [me1-104]
# Trainer (35)
4 Boss's Orders
1 Buddy-Buddy Poffin
3 Crispin
2 Eri
2 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
4 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
1 Switch
3 Team Rocket's Petrel
1 Ultra Ball
1 Xerosic's Machinations
# Energy (15)
1 Basic Darkness Energy [sv6pt5-98]
1 Basic Fighting Energy
3 Basic Grass Energy
4 Growing Grass Energy [me3-86]
4 Mist Energy
2 Spiky Energy
```

### 6. Talonflame ex / Mega Kangaskhan ex  (human, island 1)

final win 62.8% ±1.3; {'type_name': 'Fire', 'energy': 16, 'pokemon': 14, 'trainers': 30, 'rule_box': 14, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea3ff/00)

key cards: 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Mega Kangaskhan ex [me1-104], 2 Latias ex, 2 Ethan's Ho-Oh ex, 1 Iron Thorns ex, 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 53%, Mega_Rayquaza (online-6a 56%, Mega_Rayquaza (online-6a 48%, Dragapult (578/01) 90%, Dragapult (581/01) 94%, Dragapult (online-6aea6a 66%, Basic_Box (582/01) 64%, Basic_Box (online-6aea28 64%, Basic_Box (online-6ae901 68%, Slowking (584/01) 92%, Slowking (online-6ae901a 89%, Slowking (online-6aea6ad 93%, Ogerpon_Meganium_Hydrapp 40%, Ogerpon_Meganium_Hydrapp 67%, Ogerpon_Meganium_Hydrapp 39%, Alakazam_Dudunsparce (on 62%, Alakazam_Dudunsparce (on 71%, Alakazam_Dudunsparce (on 68%, Talonflame_Dusknoir (onl 76%, Talonflame_Dusknoir (onl 72%, Talonflame_Dusknoir (onl 54%, Dhelmise (online-6aea285 82%, Dhelmise (online-6ae901a 88%, Dhelmise (online-6aea6ad 51%

```
# Pokemon (14)
2 Ethan's Ho-Oh ex
1 Fezandipiti ex
1 Iron Thorns ex
2 Latias ex
2 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (30)
2 Adventure Lantern
3 Boss's Orders
2 Crispin
3 Cyrano
3 Energy Switch [me1-115]
1 Gravity Mountain
1 Hero's Cape
2 Judge
4 Legendary Pyroduct
2 Lillie's Determination
1 Lucky Helmet
1 Night Stretcher
1 Switch
4 Ultra Ball
# Energy (16)
10 Basic Fire Energy
5 Basic Lightning Energy
1 Basic Psychic Energy [sv3pt5-207]
```
