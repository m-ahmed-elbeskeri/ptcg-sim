# Deck builder report: vast_next2_u5047_final

- builder pilot: `py/python/train/runs/vast_next2/latest.pt` (update 5382), raw policy both seats for search / final screening
- verification pilots: P0 u5382 `vast_next2/latest.pt`, P1 u3754 `vast_next/latest.pt`; modes: raw net (2048 games per deck and pilot) + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats: cand; target 512 games per deck and pilot)
- search: 35 generations, 149.0 min, 3,068,640 games, 6957 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.015 x dead copies

> **Meta check flagged Crustle, Slowking** (the pilot misjudges them). They are NOT excluded: they stay in the field at their real online share (7.9% of the verification field). Win rates against them are unreliable; see the per-archetype columns below.

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| elite: Hydrapple ex / Meganium | 0.0% | 16.6% | Hydrapple ex / Meganium; Hydrapple ex / Meganium |
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00); Mega_Rayquaza (online-6aea3ff/00) |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01); Dragapult (online-6aea6ad/00) |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00); Basic_Box (online-6ae901a/00) |
| Slowking (flagged) | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00); Slowking (online-6aea6ad/00) |
| elite: Mega Kangaskhan ex / Talonflame ex | 0.0% | 4.2% | Mega Kangaskhan ex / Talonflame ex; Mega Kangaskhan ex / Talonflame ex |
| elite: Talonflame ex / Mega Kangaskhan ex | 0.0% | 4.2% | Talonflame ex / Mega Kangaskhan ex; Talonflame ex / Mega Kangaskhan ex |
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

## Verification (fresh seeds, real field, every pilot)

10 decks, 50 min; achieved search games per deck and pilot: 512-512 (target 512; a search mode counts in the conservative score from 128 games). Conservative = min over pilots/modes of the 95% lower bound - dead-card penalty.

| # | deck | role | conservative | P0 net | P0 search (n) | P1 net | P1 search (n) | flags |
|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | built | 65.4% | 71.1% ±1.8 | 79.5% ±3.2 (n=512) | 67.3% ±1.9 | 71.5% ±3.8 (n=512) |  |
| 2 | Hydrapple ex / Meganium | built | 65.1% | 70.9% ±1.8 | 74.5% ±3.7 (n=512) | 67.0% ±1.9 | 69.8% ±3.8 (n=512) |  |
| 3 | Hydrapple ex / Meganium | built | 63.4% | 68.9% ±1.9 | 76.9% ±3.3 (n=512) | 65.4% ±2.0 | 73.3% ±3.8 (n=512) |  |
| 4 | Ogerpon_Meganium_Hydrapple (online-6ae901a/0 | seed | 63.3% | 67.7% ±1.9 | 73.3% ±3.6 (n=512) | 65.2% ±1.9 | 70.7% ±3.5 (n=512) |  |
| 5 | Hydrapple ex / Meganium | built | 63.1% | 69.6% ±1.9 | 79.5% ±3.3 (n=512) | 65.1% ±2.0 | 74.9% ±3.5 (n=512) |  |
| 6 | Hydrapple ex / Meganium | built | 62.9% | 68.3% ±1.7 | 76.4% ±2.9 (n=512) | 64.6% ±1.7 | 70.9% ±3.3 (n=512) |  |
| 7 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 61.5% | 66.5% ±1.9 | 75.7% ±3.4 (n=512) | 63.5% ±2.0 | 68.6% ±3.9 (n=512) |  |
| 8 | Hydrapple ex / Meganium | built | 59.2% | 69.1% ±1.9 | 74.1% ±3.8 (n=512) | 61.1% ±2.0 | 71.5% ±3.7 (n=512) |  |
| 9 | Mega_Rayquaza (online-6a87237/01) | meta | 50.1% | 63.9% ±1.8 | 71.1% ±3.3 (n=512) | 52.0% ±1.9 | 65.8% ±3.6 (n=512) |  |
| 10 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 47.6% | 49.4% ±1.8 | 62.1% ±3.9 (n=512) | 66.9% ±1.9 | 75.9% ±3.2 (n=512) |  |

## Built minus seed (paired: same opponents, deals and seats; per pilot)

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +3.2 [+0.7, +5.8] | +1.2 [-3.6, +6.1] n=512 | +1.7 [-0.9, +4.3] | -0.9 [-6.1, +4.3] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +3.4 [+0.8, +6.0] | +6.2 [+1.5, +10.9] n=512 | +2.1 [-0.7, +4.9] | +0.8 [-4.3, +5.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +0.6 [-1.9, +3.1] | +3.2 [-1.7, +8.1] n=512 | -0.6 [-3.0, +1.8] | +0.1 [-4.5, +4.8] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +1.5 [-1.1, +4.0] | +0.9 [-4.6, +6.3] n=512 | -4.1 [-6.8, -1.4] | +0.7 [-4.2, +5.6] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +1.9 [-0.6, +4.5] | +6.3 [+1.7, +10.8] n=512 | -0.1 [-2.8, +2.5] | +4.2 [-0.2, +8.7] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +1.2 [-1.3, +3.8] | +3.6 [-1.1, +8.3] n=512 | +0.2 [-2.5, +2.8] | +2.6 [-2.1, +7.3] n=512 | **not shown** |

Per flagged archetype (P0 raw net win rate): Hydrapple ex / Meganium: Crustle 28%, Slowking 98%; Hydrapple ex / Meganium: Crustle 30%, Slowking 100%; Hydrapple ex / Meganium: Crustle 28%, Slowking 91%; Ogerpon_Meganium_Hydrapple (: Crustle 40%, Slowking 97%; Hydrapple ex / Meganium: Crustle 26%, Slowking 100%; Hydrapple ex / Meganium: Crustle 50%, Slowking 95%; Ogerpon_Meganium_Hydrapple (: Crustle 50%, Slowking 99%; Hydrapple ex / Meganium: Crustle 46%, Slowking 100%; Mega_Rayquaza (online-6a8723: Crustle 93%, Slowking 97%; Alakazam_Dudunsparce (online: Crustle 46%, Slowking 98%

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 0 (human) | 71.8% | ±2.5 | 73.5% ±1.9 | 3024 | 65.1% |  |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 71.7% | ±1.9 | 75.4% ±1.5 | 4176 | 65.4% |  |
| 3 | Hydrapple ex / Meganium | human | 2 (human) | 70.0% | ±1.3 | 75.9% ±1.6 | 4176 | 62.9% |  |
| 4 | Hydrapple ex / Meganium | human | 2 (human) | 69.0% | ±2.6 | 72.9% ±1.9 | 3024 | 59.2% |  |
| 5 | Hydrapple ex / Meganium | human | 0 (human) | 68.7% | ±2.6 | 73.9% ±1.9 | 3024 | 63.1% |  |
| 6 | Hydrapple ex / Meganium | human | 0 (human) | 68.5% | ±2.6 | 72.4% ±2.0 | 3024 | 63.4% |  |
| 7 | Hydrapple ex / Meganium | human | 0 (human) | 68.4% | ±2.6 | 73.7% ±1.9 | 3024 |  |  |
| 8 | Mega Kangaskhan ex / Talonflame ex | human | 0 (human) | 67.5% | ±1.9 | 74.4% ±1.6 | 4176 |  |  |
| 9 | Ogerpon_Meganium_Hydrapple (online-6aea285/00) | meta list | -1 (meta) | 66.9% | ±2.0 | 72.0% ±1.6 | 4176 | 61.5% |  |
| 10 | Hydrapple ex / Meganium | human | 0 (human) | 66.8% | ±2.6 | 71.0% ±2.0 | 3024 |  |  |
| 11 | Hydrapple ex / Meganium | human | 0 (human) | 66.7% | ±2.6 | 73.3% ±2.0 | 3024 |  |  |
| 12 | Hydrapple ex / Meganium | human | 1 (scratch) | 66.2% | ±2.6 | 71.9% ±2.0 | 3024 |  | thin line 1 Bayleef -> 2 Meganium |
| 13 | Mega_Rayquaza (online-6aea3ff/00) | human seed | 0 (human) | 65.9% | ±1.8 | 74.6% ±1.5 | 4176 |  |  |
| 14 | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 65.5% | ±1.9 | 73.1% ±1.6 | 4176 | 63.3% |  |
| 15 | Talonflame ex / Mega Kangaskhan ex | human | 5 (scratch) | 65.1% | ±2.6 | 72.7% ±2.0 | 3024 |  |  |
| 16 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 64.6% | ±1.9 | 72.4% ±1.5 | 4176 | 50.1% |  |
| 17 | Talonflame ex / Mega Kangaskhan ex | human | 4 (human) | 64.4% | ±1.9 | 72.2% ±1.7 | 4176 |  |  |
| 18 | Talonflame ex / Mega Kangaskhan ex | human | 1 (scratch) | 64.1% | ±1.9 | 72.2% ±1.6 | 4176 |  |  |
| 19 | Mega Kangaskhan ex / Talonflame ex | human | 0 (human) | 65.5% | ±1.9 | 72.2% ±1.6 | 4176 |  | DEAD 1x Lopunny (no Buneary in the list, no ability that puts it into play) |
| 20 | Talonflame ex / Mega Kangaskhan ex | human | 6 (human) | 62.8% | ±2.6 | 71.0% ±2.0 | 3024 |  |  |
| 21 | Talonflame ex / Mega Kangaskhan ex | human | 6 (human) | 62.1% | ±2.5 | 70.8% ±2.0 | 3024 |  |  |
| 22 | Crustle (584/04) | human seed | 6 (human) | 60.1% | ±1.7 | 66.0% ±1.2 | 4176 |  |  |
| 23 | Alakazam_Dudunsparce (online-6aea285/00) | meta list | -1 (meta) | 50.1% | ±1.9 | 53.6% ±1.5 | 4176 | 47.6% |  |
| 24 | Dhelmise (online-6aea6ad/00) | human seed | 6 (human) | 49.1% | ±1.8 | 57.8% ±1.7 | 4176 |  |  |
| 25 | Talonflame_Dusknoir (online-6aea6ad/00) | human seed | 4 (human) | 48.4% | ±2.0 | 51.1% ±1.8 | 4176 |  |  |
| 26 | Alakazam_Dudunsparce (online-6aea6ad/00) | human seed | 2 (human) | 47.8% | ±1.8 | 53.4% ±1.5 | 4176 |  |  |
| 27 | Dhelmise (online-6aea285/00) | meta list | -1 (meta) | 47.6% | ±1.9 | 52.7% ±1.5 | 4176 |  |  |
| 28 | Lopunny_Dudunsparce (online-6aea6ad/05) | human seed | 4 (human) | 46.5% | ±1.8 | 55.2% ±1.7 | 4176 |  |  |
| 29 | Basic_Box (online-6ae901a/00) | human seed | 4 (human) | 35.2% | ±1.6 | 41.5% ±1.6 | 4176 |  |  |
| 30 | Talonflame_Dusknoir (online-6aea285/00) | meta list | -1 (meta) | 34.9% | ±1.9 | 37.8% ±1.7 | 4176 |  |  |
| 31 | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 2 (human) | 34.3% | ±1.7 | 39.0% ±1.7 | 4176 |  |  |
| 32 | Basic_Box (582/01) | meta list | -1 (meta) | 34.0% | ±1.6 | 39.9% ±1.6 | 4176 |  |  |
| 33 | N_s_Zoroark (online-6aea6ad/00) | human seed | 0 (human) | 33.9% | ±1.5 | 40.9% ±1.7 | 4176 |  |  |
| 34 | Dragapult (online-6aea6ad/00) | human seed | 2 (human) | 31.7% | ±1.6 | 37.7% ±1.7 | 4176 |  |  |
| 35 | Dragapult (578/01) | meta list | -1 (meta) | 23.1% | ±1.4 | 27.8% ±1.4 | 4176 |  |  |
| 36 | Slowking (584/01) | meta list | -1 (meta) | 15.8% | ±1.1 | 20.0% ±1.2 | 4176 |  |  |
| 37 | Slowking (online-6aea6ad/00) | human seed | 6 (human) | 13.0% | ±1.0 | 16.4% ±1.2 | 4176 |  |  |

## List sanity: 2 of 37 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Hydrapple ex / Meganium (#12): thin line 1 Bayleef -> 2 Meganium
- Mega Kangaskhan ex / Talonflame ex (#19): DEAD 1x Lopunny (no Buneary in the list, no ability that puts it into play)

Built decks by origin: {'human': 17}

### 1. Hydrapple ex / Meganium  (human, island 0)

final win 71.7% ±1.9; {'type_name': 'Grass', 'energy': 18, 'pokemon': 20, 'trainers': 22, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 62%, Mega_Rayquaza (online-6a 72%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 93%, Dragapult (581/01) 94%, Dragapult (online-6aea6a 88%, Basic_Box (582/01) 87%, Basic_Box (online-6aea28 88%, Basic_Box (online-6ae901 91%, Slowking (584/01) 96%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 95%, Ogerpon_Meganium_Hydrapp 59%, Ogerpon_Meganium_Hydrapp 56%, Ogerpon_Meganium_Hydrapp 55%, Alakazam_Dudunsparce (on 53%, Alakazam_Dudunsparce (on 66%, Alakazam_Dudunsparce (on 49%, Talonflame_Dusknoir (onl 73%, Talonflame_Dusknoir (onl 74%, Talonflame_Dusknoir (onl 67%, Dhelmise (online-6aea285 78%, Dhelmise (online-6ae901a 92%, Dhelmise (online-6aea6ad 78%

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
# Trainer (22)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
4 Ultra Ball
1 Unfair Stamp
# Energy (18)
18 Basic Grass Energy
```

### 2. Hydrapple ex / Meganium  (human, island 0)

final win 71.8% ±2.5; {'type_name': 'Grass', 'energy': 17, 'pokemon': 20, 'trainers': 23, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 68%, Mega_Rayquaza (online-6a 58%, Mega_Rayquaza (online-6a 66%, Dragapult (578/01) 82%, Dragapult (581/01) 96%, Dragapult (online-6aea6a 88%, Basic_Box (582/01) 86%, Basic_Box (online-6aea28 82%, Basic_Box (online-6ae901 78%, Slowking (584/01) 98%, Slowking (online-6ae901a 92%, Slowking (online-6aea6ad 96%, Ogerpon_Meganium_Hydrapp 44%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 64%, Alakazam_Dudunsparce (on 54%, Alakazam_Dudunsparce (on 52%, Alakazam_Dudunsparce (on 64%, Talonflame_Dusknoir (onl 66%, Talonflame_Dusknoir (onl 66%, Talonflame_Dusknoir (onl 60%, Dhelmise (online-6aea285 70%, Dhelmise (online-6ae901a 92%, Dhelmise (online-6aea6ad 80%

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
# Trainer (23)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (17)
17 Basic Grass Energy
```

### 3. Hydrapple ex / Meganium  (human, island 0)

final win 68.5% ±2.6; {'type_name': 'Grass', 'energy': 12, 'pokemon': 22, 'trainers': 26, 'rule_box': 10, 'stage2': 5}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 3 Hydrapple ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Celebi [me1-12], 2 Bayleef [me1-9]

per opponent: Mega_Rayquaza (online-6a 56%, Mega_Rayquaza (online-6a 58%, Mega_Rayquaza (online-6a 52%, Dragapult (578/01) 90%, Dragapult (581/01) 94%, Dragapult (online-6aea6a 86%, Basic_Box (582/01) 84%, Basic_Box (online-6aea28 80%, Basic_Box (online-6ae901 80%, Slowking (584/01) 96%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 58%, Ogerpon_Meganium_Hydrapp 66%, Ogerpon_Meganium_Hydrapp 68%, Alakazam_Dudunsparce (on 56%, Alakazam_Dudunsparce (on 76%, Alakazam_Dudunsparce (on 60%, Talonflame_Dusknoir (onl 70%, Talonflame_Dusknoir (onl 69%, Talonflame_Dusknoir (onl 63%, Dhelmise (online-6aea285 58%, Dhelmise (online-6ae901a 90%, Dhelmise (online-6aea6ad 88%

```
# Pokemon (22)
2 Applin [sv6-17]
2 Bayleef [me1-9]
2 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
3 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (26)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
2 Judge
1 Lana's Aid
4 Lillie's Determination
3 Night Stretcher
1 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (12)
12 Basic Grass Energy
```

### 4. Hydrapple ex / Meganium  (human, island 0)

final win 68.7% ±2.6; {'type_name': 'Grass', 'energy': 13, 'pokemon': 22, 'trainers': 25, 'rule_box': 10, 'stage2': 5}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 3 Hydrapple ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Celebi [me1-12], 2 Bayleef [me1-9]

per opponent: Mega_Rayquaza (online-6a 58%, Mega_Rayquaza (online-6a 66%, Mega_Rayquaza (online-6a 62%, Dragapult (578/01) 92%, Dragapult (581/01) 90%, Dragapult (online-6aea6a 80%, Basic_Box (582/01) 82%, Basic_Box (online-6aea28 88%, Basic_Box (online-6ae901 84%, Slowking (584/01) 96%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 96%, Ogerpon_Meganium_Hydrapp 46%, Ogerpon_Meganium_Hydrapp 46%, Ogerpon_Meganium_Hydrapp 52%, Alakazam_Dudunsparce (on 62%, Alakazam_Dudunsparce (on 76%, Alakazam_Dudunsparce (on 68%, Talonflame_Dusknoir (onl 69%, Talonflame_Dusknoir (onl 71%, Talonflame_Dusknoir (onl 66%, Dhelmise (online-6aea285 66%, Dhelmise (online-6ae901a 92%, Dhelmise (online-6aea6ad 76%

```
# Pokemon (22)
2 Applin [sv6-17]
2 Bayleef [me1-9]
2 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
3 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
4 Teal Mask Ogerpon ex
# Trainer (25)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
2 Judge
1 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
1 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (13)
13 Basic Grass Energy
```

### 5. Hydrapple ex / Meganium  (human, island 2)

final win 70.0% ±1.3; {'type_name': 'Grass', 'energy': 19, 'pokemon': 21, 'trainers': 20, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 62%, Mega_Rayquaza (online-6a 68%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 88%, Dragapult (581/01) 92%, Dragapult (online-6aea6a 90%, Basic_Box (582/01) 85%, Basic_Box (online-6aea28 88%, Basic_Box (online-6ae901 86%, Slowking (584/01) 97%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 53%, Ogerpon_Meganium_Hydrapp 54%, Ogerpon_Meganium_Hydrapp 69%, Alakazam_Dudunsparce (on 53%, Alakazam_Dudunsparce (on 64%, Alakazam_Dudunsparce (on 66%, Talonflame_Dusknoir (onl 73%, Talonflame_Dusknoir (onl 70%, Talonflame_Dusknoir (onl 59%, Dhelmise (online-6aea285 56%, Dhelmise (online-6ae901a 90%, Dhelmise (online-6aea6ad 79%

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
1 Tapu Bulu
4 Teal Mask Ogerpon ex
# Trainer (20)
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
4 Ultra Ball
1 Unfair Stamp
# Energy (19)
19 Basic Grass Energy
```

### 6. Hydrapple ex / Meganium  (human, island 2)

final win 69.0% ±2.6; {'type_name': 'Grass', 'energy': 17, 'pokemon': 22, 'trainers': 21, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Celebi [me1-12], 2 Bayleef [me1-9]

per opponent: Mega_Rayquaza (online-6a 62%, Mega_Rayquaza (online-6a 50%, Mega_Rayquaza (online-6a 52%, Dragapult (578/01) 96%, Dragapult (581/01) 92%, Dragapult (online-6aea6a 86%, Basic_Box (582/01) 92%, Basic_Box (online-6aea28 88%, Basic_Box (online-6ae901 90%, Slowking (584/01) 96%, Slowking (online-6ae901a 94%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 40%, Ogerpon_Meganium_Hydrapp 50%, Ogerpon_Meganium_Hydrapp 50%, Alakazam_Dudunsparce (on 48%, Alakazam_Dudunsparce (on 66%, Alakazam_Dudunsparce (on 64%, Talonflame_Dusknoir (onl 68%, Talonflame_Dusknoir (onl 66%, Talonflame_Dusknoir (onl 53%, Dhelmise (online-6aea285 54%, Dhelmise (online-6ae901a 90%, Dhelmise (online-6aea6ad 74%

```
# Pokemon (22)
2 Applin [sv6-17]
2 Bayleef [me1-9]
2 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
1 Tapu Bulu
4 Teal Mask Ogerpon ex
# Trainer (21)
3 Bug Catching Set
4 Forest of Vitality
2 Judge
1 Lana's Aid
4 Lillie's Determination
1 Night Stretcher
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (17)
17 Basic Grass Energy
```
