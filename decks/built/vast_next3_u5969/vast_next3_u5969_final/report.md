# Deck builder report: vast_next3_u5969_final

- builder pilot: `py/python/train/runs/vast_next3/latest.pt` (update 6000), raw policy both seats for search / final screening
- verification pilots: P0 u6000 `vast_next3/latest.pt`, P1 u5382 `vast_next2/latest.pt`; modes: raw net (2048 games per deck and pilot) + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats: cand; target 512 games per deck and pilot)
- search: 35 generations, 144.8 min, 3,083,072 games, 6957 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.015 x dead copies

> **Meta check flagged Crustle, Slowking** (the pilot misjudges them). They are NOT excluded: they stay in the field at their real online share (7.9% of the verification field). Win rates against them are unreliable; see the per-archetype columns below.

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00); Mega_Rayquaza (online-6aea3ff/00) |
| elite: Crustle / Mega Kangaskhan ex | 0.0% | 11.6% | Crustle / Mega Kangaskhan ex; Crustle / Mega Kangaskhan ex |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01); Dragapult (online-6aea6ad/00) |
| elite: Meganium / Hydrapple ex | 0.0% | 7.0% | Meganium / Hydrapple ex |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00); Basic_Box (online-6ae901a/00) |
| Slowking (flagged) | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00); Slowking (online-6aea6ad/00) |
| elite: Hydrapple ex / Meganium | 0.0% | 4.3% | Hydrapple ex / Meganium; Hydrapple ex / Meganium |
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
| elite: Crustle / Hydreigon ex | 0.0% | 2.1% | Crustle / Hydreigon ex |
| Festival_Lead | 1.9% | 2.1% | Festival_Lead (online-6aea6ad/00); Festival_Lead (online-6aea3ff/00); Festival_Lead (579/03) |
| Dragapult_Blaziken | 1.8% | 2.0% | Dragapult_Blaziken (606/01); Dragapult_Blaziken (online-6aea285/00); Dragapult_Blaziken (online-6ae901a/00) |
| Greninja | 1.7% | 1.8% | Greninja (online-6aea285/00); Greninja (online-6ae901a/00); Greninja (online-6af06b6/00) |
| Rocket_s_Honchkrow | 1.7% | 1.8% | Rocket_s_Honchkrow (online-6aea285/00); Rocket_s_Honchkrow (online-6af06b6/00); Rocket_s_Honchkrow (584/02) |
| Sharpedo_Toxtricity | 1.6% | 1.7% | Sharpedo_Toxtricity (online-6aea285/00); Sharpedo_Toxtricity (online-6ae901a/00); Sharpedo_Toxtricity (581/03) |

## Verification (fresh seeds, real field, every pilot)

12 decks, 30 min; achieved search games per deck and pilot: 512-512 (target 512; a search mode counts in the conservative score from 128 games). Conservative = min over pilots/modes of the 95% lower bound - dead-card penalty.

| # | deck | role | conservative | P0 net | P0 search (n) | P1 net | P1 search (n) | flags |
|---|---|---|---|---|---|---|---|---|
| 1 | Crustle (584/04) | seed | 63.4% | 67.6% ±1.7 | 70.0% ±3.2 (n=512) | 65.0% ±1.6 | 66.9% ±3.5 (n=512) |  |
| 2 | Crustle / Mega Kangaskhan ex | built | 62.5% | 67.3% ±1.7 | 69.2% ±3.0 (n=512) | 64.1% ±1.5 | 65.9% ±3.0 (n=512) |  |
| 3 | Crustle / Mega Kangaskhan ex | built | 62.2% | 64.9% ±1.8 | 71.3% ±3.6 (n=512) | 63.8% ±1.7 | 67.8% ±3.3 (n=512) |  |
| 4 | Crustle / Mega Kangaskhan ex | built | 62.0% | 67.4% ±1.7 | 71.0% ±3.2 (n=512) | 63.6% ±1.6 | 69.5% ±3.0 (n=512) |  |
| 5 | Crustle / Mega Kangaskhan ex | built | 61.5% | 64.8% ±1.8 | 66.0% ±3.5 (n=512) | 63.2% ±1.7 | 67.1% ±3.7 (n=512) |  |
| 6 | Crustle / Mega Kangaskhan ex | built | 61.4% | 65.2% ±1.8 | 71.0% ±3.8 (n=512) | 63.5% ±1.7 | 64.8% ±3.4 (n=512) |  |
| 7 | Crustle / Mega Kangaskhan ex | built | 60.7% | 65.1% ±1.7 | 68.4% ±3.3 (n=512) | 62.4% ±1.7 | 65.5% ±3.1 (n=512) |  |
| 8 | Crustle / Mega Kangaskhan ex | built | 59.5% | 65.8% ±1.8 | 66.8% ±3.4 (n=512) | 62.7% ±1.7 | 68.2% ±3.4 (n=512) | DEAD 1x Hydreigon ex (no Zweilous in the list and no Rare Candy line, no ability that puts it into play) |
| 9 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 56.1% | 58.0% ±1.9 | 61.3% ±4.1 (n=512) | 66.3% ±1.9 | 74.6% ±3.7 (n=512) |  |
| 10 | Crustle / Mega Kangaskhan ex | built | 53.2% | 63.4% ±1.8 | 67.3% ±3.7 (n=512) | 54.9% ±1.7 | 62.4% ±3.2 (n=512) |  |
| 11 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 49.2% | 56.7% ±1.9 | 63.4% ±3.8 (n=512) | 51.1% ±1.8 | 60.4% ±3.8 (n=512) |  |
| 12 | Dhelmise (online-6aea285/00) | meta | 48.1% | 55.3% ±1.9 | 62.1% ±4.1 (n=512) | 49.9% ±1.8 | 58.2% ±3.9 (n=512) |  |

## Built minus seed (paired: same opponents, deals and seats; per pilot)

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -0.2 [-2.4, +2.0] | +1.0 [-3.3, +5.3] n=512 | -1.4 [-3.5, +0.7] | +2.6 [-2.0, +7.1] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -2.4 [-4.8, -0.1] | +1.0 [-4.0, +6.1] n=512 | -1.5 [-3.8, +0.8] | -2.1 [-7.0, +2.8] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -2.7 [-5.0, -0.4] | +1.2 [-3.5, +6.0] n=512 | -1.2 [-3.4, +1.0] | +0.9 [-3.6, +5.4] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -0.3 [-2.6, +2.0] | -0.8 [-5.1, +3.6] n=512 | -0.9 [-3.1, +1.2] | -1.0 [-5.8, +3.7] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -2.8 [-5.3, -0.4] | -4.0 [-8.6, +0.6] n=512 | -1.8 [-4.0, +0.5] | +0.2 [-4.6, +5.0] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -1.8 [-4.1, +0.6] | -3.2 [-7.9, +1.4] n=512 | -2.3 [-4.4, -0.3] | +1.3 [-3.6, +6.2] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -2.5 [-4.9, -0.1] | -1.7 [-6.2, +2.8] n=512 | -2.6 [-4.8, -0.4] | -1.4 [-5.7, +3.0] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -4.2 [-6.7, -1.8] | -2.7 [-7.5, +2.0] n=512 | -10.1 [-12.4, -7.8] | -4.5 [-9.1, +0.1] n=512 | **not shown** |

Per flagged archetype (P0 raw net win rate): Crustle (584/04): Crustle 41%, Slowking 98%; Crustle / Mega Kangaskhan ex: Crustle 52%, Slowking 99%; Crustle / Mega Kangaskhan ex: Crustle 39%, Slowking 100%; Crustle / Mega Kangaskhan ex: Crustle 48%, Slowking 99%; Crustle / Mega Kangaskhan ex: Crustle 30%, Slowking 100%; Crustle / Mega Kangaskhan ex: Crustle 46%, Slowking 98%; Crustle / Mega Kangaskhan ex: Crustle 59%, Slowking 100%; Crustle / Mega Kangaskhan ex: Crustle 57%, Slowking 100%; Ogerpon_Meganium_Hydrapple (: Crustle 26%, Slowking 99%; Crustle / Mega Kangaskhan ex: Crustle 46%, Slowking 96%; Alakazam_Dudunsparce (online: Crustle 69%, Slowking 95%; Dhelmise (online-6aea285/00): Crustle 67%, Slowking 90%

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Crustle / Mega Kangaskhan ex | human | 2 (human) | 67.0% | ±1.5 | 70.1% ±1.5 | 4080 | 62.0% |  |
| 2 | Crustle / Mega Kangaskhan ex | human | 0 (human) | 65.8% | ±2.1 | 70.1% ±1.9 | 3024 | 61.4% |  |
| 3 | Crustle (584/04) | human seed | 6 (human) | 65.6% | ±1.6 | 69.4% ±1.5 | 4080 | 63.4% |  |
| 4 | Crustle / Mega Kangaskhan ex | human | 1 (scratch) | 64.8% | ±2.2 | 68.9% ±1.9 | 3024 | 62.2% |  |
| 5 | Crustle / Mega Kangaskhan ex | human | 2 (human) | 64.6% | ±1.6 | 68.9% ±1.5 | 4080 | 62.5% |  |
| 6 | Crustle / Mega Kangaskhan ex | human | 1 (scratch) | 64.5% | ±2.2 | 68.7% ±1.9 | 3024 | 61.5% |  |
| 7 | Crustle / Mega Kangaskhan ex | human | 0 (human) | 65.6% | ±2.1 | 68.6% ±1.9 | 3024 | 59.5% | DEAD 1x Hydreigon ex (no Zweilous in the list and no Rare Candy line, no ability that puts it into play) |
| 8 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 64.1% | ±2.1 | 68.5% ±1.9 | 3024 | 60.7% |  |
| 9 | Crustle / Mega Kangaskhan ex | human | 7 (scratch) | 63.6% | ±2.1 | 66.5% ±1.9 | 3024 | 53.2% |  |
| 10 | Crustle / Mega Kangaskhan ex | human | 7 (scratch) | 63.0% | ±2.1 | 66.6% ±1.9 | 3024 |  |  |
| 11 | Hydrapple ex / Meganium | human | 0 (human) | 62.6% | ±1.7 | 70.0% ±1.6 | 4080 |  |  |
| 12 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 61.7% | ±2.1 | 64.8% ±1.9 | 3024 |  |  |
| 13 | Hydrapple ex / Meganium | human | 0 (human) | 61.4% | ±2.1 | 69.4% ±1.9 | 3024 |  |  |
| 14 | Hydrapple ex / Meganium | human | 4 (human) | 61.1% | ±2.2 | 68.6% ±2.0 | 3024 |  |  |
| 15 | Hydrapple ex / Meganium | human | 1 (scratch) | 61.0% | ±2.0 | 70.7% ±1.9 | 3024 |  |  |
| 16 | Hydrapple ex / Meganium | human | 3 (scratch) | 60.6% | ±2.1 | 68.7% ±2.0 | 3024 |  |  |
| 17 | Meganium / Hydrapple ex | human | 4 (human) | 60.2% | ±1.6 | 65.7% ±1.7 | 4080 |  | thin line 1 Applin -> 2 Dipplin |
| 18 | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 58.9% | ±1.7 | 66.8% ±1.7 | 4080 |  |  |
| 19 | Alakazam_Dudunsparce (online-6aea285/00) | meta list | -1 (meta) | 58.3% | ±1.7 | 60.1% ±1.7 | 4080 | 49.2% |  |
| 20 | Ogerpon_Meganium_Hydrapple (online-6aea285/00) | meta list | -1 (meta) | 58.1% | ±1.7 | 65.3% ±1.7 | 4080 | 56.1% |  |
| 21 | Mega_Rayquaza (online-6aea3ff/00) | human seed | 0 (human) | 55.8% | ±1.7 | 59.5% ±1.7 | 4080 |  |  |
| 22 | Dhelmise (online-6aea285/00) | meta list | -1 (meta) | 55.6% | ±1.7 | 57.5% ±1.7 | 4080 | 48.1% |  |
| 23 | Dhelmise (online-6aea6ad/00) | human seed | 6 (human) | 55.2% | ±1.7 | 59.9% ±1.7 | 4080 |  |  |
| 24 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 54.6% | ±1.7 | 59.0% ±1.7 | 4080 |  |  |
| 25 | Talonflame_Dusknoir (online-6aea6ad/00) | human seed | 4 (human) | 53.6% | ±1.8 | 57.5% ±1.8 | 4080 |  |  |
| 26 | Lopunny_Dudunsparce (online-6aea6ad/05) | human seed | 4 (human) | 53.2% | ±1.8 | 54.4% ±1.8 | 4080 |  |  |
| 27 | Alakazam_Dudunsparce (online-6aea6ad/00) | human seed | 2 (human) | 51.8% | ±1.5 | 56.6% ±1.6 | 4080 |  |  |
| 28 | Talonflame_Dusknoir (online-6aea285/00) | meta list | -1 (meta) | 41.8% | ±1.7 | 45.6% ±1.8 | 4080 |  |  |
| 29 | N_s_Zoroark (online-6aea6ad/00) | human seed | 0 (human) | 38.6% | ±1.6 | 46.4% ±1.8 | 4080 |  |  |
| 30 | Basic_Box (582/01) | meta list | -1 (meta) | 37.4% | ±1.6 | 43.7% ±1.7 | 4080 |  |  |
| 31 | Basic_Box (online-6ae901a/00) | human seed | 4 (human) | 37.3% | ±1.6 | 44.8% ±1.8 | 4080 |  |  |
| 32 | Dragapult (online-6aea6ad/00) | human seed | 2 (human) | 35.8% | ±1.5 | 43.8% ±1.8 | 4080 |  |  |
| 33 | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 2 (human) | 32.1% | ±1.5 | 39.9% ±1.8 | 4080 |  |  |
| 34 | Dragapult (578/01) | meta list | -1 (meta) | 29.0% | ±1.5 | 34.2% ±1.7 | 4080 |  |  |
| 35 | Slowking (584/01) | meta list | -1 (meta) | 16.9% | ±1.1 | 21.4% ±1.4 | 4080 |  |  |
| 36 | Slowking (online-6aea6ad/00) | human seed | 6 (human) | 13.8% | ±1.1 | 17.6% ±1.3 | 4080 |  |  |

## List sanity: 2 of 36 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Crustle / Mega Kangaskhan ex (#7): DEAD 1x Hydreigon ex (no Zweilous in the list and no Rare Candy line, no ability that puts it into play)
- Meganium / Hydrapple ex (#17): thin line 1 Applin -> 2 Dipplin

Built decks by origin: {'human': 16}

### 1. Crustle / Mega Kangaskhan ex  (human, island 2)

final win 64.6% ±1.6; {'type_name': 'Grass', 'energy': 14, 'pokemon': 10, 'trainers': 36, 'rule_box': 3, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Crustle [sv10-12], 3 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Mist Energy

per opponent: Mega_Rayquaza (online-6a 42%, Mega_Rayquaza (online-6a 42%, Mega_Rayquaza (online-6a 46%, Dragapult (578/01) 97%, Dragapult (581/01) 96%, Dragapult (online-6aea6a 97%, Basic_Box (582/01) 81%, Basic_Box (online-6aea28 90%, Basic_Box (online-6ae901 92%, Slowking (584/01) 97%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 97%, Ogerpon_Meganium_Hydrapp 69%, Ogerpon_Meganium_Hydrapp 76%, Ogerpon_Meganium_Hydrapp 73%, Alakazam_Dudunsparce (on 58%, Alakazam_Dudunsparce (on 92%, Alakazam_Dudunsparce (on 85%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 56%, Talonflame_Dusknoir (onl 64%, Dhelmise (online-6aea285 51%, Dhelmise (online-6ae901a 46%, Dhelmise (online-6aea6ad 42%

```
# Pokemon (10)
4 Crustle [sv10-12]
3 Dwebble [sv10-11]
3 Mega Kangaskhan ex [me1-104]
# Trainer (36)
2 Battle Cage
4 Boss's Orders
2 Buddy-Buddy Poffin
4 Crispin
2 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
2 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
4 Team Rocket's Petrel
3 Xerosic's Machinations
# Energy (14)
2 Basic Darkness Energy [sv6pt5-98]
2 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
4 Mist Energy
1 Spiky Energy
```

### 2. Crustle / Mega Kangaskhan ex  (human, island 1)

final win 64.8% ±2.2; {'type_name': 'Grass', 'energy': 15, 'pokemon': 9, 'trainers': 36, 'rule_box': 3, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Mist Energy

per opponent: Mega_Rayquaza (online-6a 52%, Mega_Rayquaza (online-6a 48%, Mega_Rayquaza (online-6a 50%, Dragapult (578/01) 96%, Dragapult (581/01) 92%, Dragapult (online-6aea6a 92%, Basic_Box (582/01) 80%, Basic_Box (online-6aea28 96%, Basic_Box (online-6ae901 82%, Slowking (584/01) 98%, Slowking (online-6ae901a 94%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 76%, Ogerpon_Meganium_Hydrapp 74%, Ogerpon_Meganium_Hydrapp 74%, Alakazam_Dudunsparce (on 54%, Alakazam_Dudunsparce (on 86%, Alakazam_Dudunsparce (on 90%, Talonflame_Dusknoir (onl 74%, Talonflame_Dusknoir (onl 66%, Talonflame_Dusknoir (onl 58%, Dhelmise (online-6aea285 56%, Dhelmise (online-6ae901a 50%, Dhelmise (online-6aea6ad 36%

```
# Pokemon (9)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
3 Mega Kangaskhan ex [me1-104]
# Trainer (36)
2 Battle Cage
4 Boss's Orders
3 Buddy-Buddy Poffin
4 Crispin
2 Festival Grounds [sv6-149]
1 Hero's Cape
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
2 Prism Tower
4 Team Rocket's Petrel
3 Xerosic's Machinations
# Energy (15)
2 Basic Darkness Energy [sv6pt5-98]
3 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
4 Mist Energy
1 Spiky Energy
```

### 3. Crustle / Mega Kangaskhan ex  (human, island 2)

final win 67.0% ±1.5; {'type_name': 'Grass', 'energy': 16, 'pokemon': 9, 'trainers': 35, 'rule_box': 3, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Mist Energy

per opponent: Mega_Rayquaza (online-6a 52%, Mega_Rayquaza (online-6a 48%, Mega_Rayquaza (online-6a 39%, Dragapult (578/01) 95%, Dragapult (581/01) 96%, Dragapult (online-6aea6a 99%, Basic_Box (582/01) 84%, Basic_Box (online-6aea28 94%, Basic_Box (online-6ae901 92%, Slowking (584/01) 98%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 79%, Ogerpon_Meganium_Hydrapp 74%, Ogerpon_Meganium_Hydrapp 79%, Alakazam_Dudunsparce (on 57%, Alakazam_Dudunsparce (on 88%, Alakazam_Dudunsparce (on 89%, Talonflame_Dusknoir (onl 77%, Talonflame_Dusknoir (onl 58%, Talonflame_Dusknoir (onl 62%, Dhelmise (online-6aea285 55%, Dhelmise (online-6ae901a 60%, Dhelmise (online-6aea6ad 50%

```
# Pokemon (9)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
3 Mega Kangaskhan ex [me1-104]
# Trainer (35)
4 Boss's Orders
2 Buddy-Buddy Poffin
4 Crispin
2 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
4 Team Rocket's Petrel
3 Xerosic's Machinations
# Energy (16)
2 Basic Darkness Energy [sv6pt5-98]
4 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
4 Mist Energy
1 Spiky Energy
```

### 4. Crustle / Mega Kangaskhan ex  (human, island 1)

final win 64.5% ±2.2; {'type_name': 'Grass', 'energy': 14, 'pokemon': 9, 'trainers': 37, 'rule_box': 3, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Growing Grass Energy [me3-86]

per opponent: Mega_Rayquaza (online-6a 44%, Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 46%, Dragapult (578/01) 88%, Dragapult (581/01) 98%, Dragapult (online-6aea6a 90%, Basic_Box (582/01) 82%, Basic_Box (online-6aea28 96%, Basic_Box (online-6ae901 86%, Slowking (584/01) 98%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 96%, Ogerpon_Meganium_Hydrapp 80%, Ogerpon_Meganium_Hydrapp 74%, Ogerpon_Meganium_Hydrapp 76%, Alakazam_Dudunsparce (on 54%, Alakazam_Dudunsparce (on 80%, Alakazam_Dudunsparce (on 80%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 64%, Dhelmise (online-6aea285 40%, Dhelmise (online-6ae901a 54%, Dhelmise (online-6aea6ad 54%

```
# Pokemon (9)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
3 Mega Kangaskhan ex [me1-104]
# Trainer (37)
2 Battle Cage
4 Boss's Orders
3 Buddy-Buddy Poffin
4 Crispin
2 Festival Grounds [sv6-149]
1 Hero's Cape
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
3 Prism Tower
4 Team Rocket's Petrel
3 Xerosic's Machinations
# Energy (14)
2 Basic Darkness Energy [sv6pt5-98]
3 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
3 Mist Energy
1 Spiky Energy
```

### 5. Crustle / Mega Kangaskhan ex  (human, island 0)

final win 65.8% ±2.1; {'type_name': 'Grass', 'energy': 13, 'pokemon': 10, 'trainers': 37, 'rule_box': 4, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Crispin, 4 Boss's Orders, 4 Growing Grass Energy [me3-86]

per opponent: Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 52%, Mega_Rayquaza (online-6a 50%, Dragapult (578/01) 98%, Dragapult (581/01) 96%, Dragapult (online-6aea6a 94%, Basic_Box (582/01) 88%, Basic_Box (online-6aea28 82%, Basic_Box (online-6ae901 84%, Slowking (584/01) 98%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 72%, Ogerpon_Meganium_Hydrapp 74%, Ogerpon_Meganium_Hydrapp 72%, Alakazam_Dudunsparce (on 46%, Alakazam_Dudunsparce (on 88%, Alakazam_Dudunsparce (on 86%, Talonflame_Dusknoir (onl 76%, Talonflame_Dusknoir (onl 66%, Talonflame_Dusknoir (onl 68%, Dhelmise (online-6aea285 62%, Dhelmise (online-6ae901a 64%, Dhelmise (online-6aea6ad 46%

```
# Pokemon (10)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
4 Mega Kangaskhan ex [me1-104]
# Trainer (37)
1 Battle Cage
4 Boss's Orders
2 Buddy-Buddy Poffin
4 Crispin
2 Festival Grounds [sv6-149]
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
2 Lumiose City
3 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
4 Team Rocket's Petrel
3 Xerosic's Machinations
# Energy (13)
2 Basic Darkness Energy [sv6pt5-98]
2 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
3 Mist Energy
1 Spiky Energy
```

### 6. Crustle / Mega Kangaskhan ex  (human, island 6)

final win 64.1% ±2.1; {'type_name': 'Grass', 'energy': 15, 'pokemon': 9, 'trainers': 36, 'rule_box': 3, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 3 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Pokégear 3.0, 4 Jumbo Ice Cream [me2-91], 4 Boss's Orders, 4 Growing Grass Energy [me3-86], 3 Team Rocket's Petrel

per opponent: Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 44%, Mega_Rayquaza (online-6a 30%, Dragapult (578/01) 94%, Dragapult (581/01) 92%, Dragapult (online-6aea6a 94%, Basic_Box (582/01) 82%, Basic_Box (online-6aea28 96%, Basic_Box (online-6ae901 88%, Slowking (584/01) 98%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 78%, Ogerpon_Meganium_Hydrapp 70%, Ogerpon_Meganium_Hydrapp 70%, Alakazam_Dudunsparce (on 54%, Alakazam_Dudunsparce (on 88%, Alakazam_Dudunsparce (on 90%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 72%, Talonflame_Dusknoir (onl 56%, Dhelmise (online-6aea285 50%, Dhelmise (online-6ae901a 34%, Dhelmise (online-6aea6ad 64%

```
# Pokemon (9)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
3 Mega Kangaskhan ex [me1-104]
# Trainer (36)
1 Area Zero Underdepths
4 Boss's Orders
1 Brave Bangle [rsv10pt5-80]
2 Buddy-Buddy Poffin
3 Crispin
1 Enhanced Hammer
2 Festival Grounds [sv6-149]
1 Hero's Cape
3 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
1 Philippe
4 Pokégear 3.0
3 Team Rocket's Petrel
2 Xerosic's Machinations
# Energy (15)
1 Basic Darkness Energy [sv6pt5-98]
1 Basic Fire Energy
4 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
3 Mist Energy
1 Spiky Energy
```
