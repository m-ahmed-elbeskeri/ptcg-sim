# Deck builder report: vast_next5_u12373_final

- builder pilot: `py/python/train/runs/vast_next5/latest.pt` (update 12500), raw policy both seats for search / final screening
- verification pilots: P0 u12500 `vast_next5/latest.pt`, P1 u5969 `vast_next3/u5969.pt`; modes: raw net (2048 games per deck and pilot) + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats: cand; target 512 games per deck and pilot)
- search: 54 generations, 180.8 min, 4,568,940 games, 10605 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.04 x dead copies

## Best deck per type

One deck per type (the type of its main attacker), whatever its origin; win rate vs the real meta field from the final evaluation. Lists: `decks/built/vast_next5_u12373/vast_next5_u12373_final/best_by_type/`.

| type | deck | origin | win vs field | 95% CI | verified (worst pilot) |
|---|---|---|---|---|---|
| Grass | Hydrapple ex / Meganium | human | 70.3% | ±2.5 | 66.3% |
| Colorless | Mega Lopunny ex / Dudunsparce | human | 59.5% | ±2.6 | 46.9% |
| Psychic | Alakazam_Dudunsparce (online-6aea285/00) | meta list | 59.0% | ±1.9 | 56.9% |
| Water | Mega Froslass ex / Mega Lopunny ex | human | 57.1% | ±2.0 | - |
| Dragon | Dragapult (online-6aea6ad/00) | human seed | 41.9% | ±1.9 | - |
| Darkness | N_s_Zoroark (online-6aea6ad/00) | human seed | 39.6% | ±1.8 | - |
| Lightning | Kilowattrel / Snorlax | scratch | 5.6% | ±1.3 | 0.7% |
| Metal | Hop's Corviknight / Delcatty | scratch | 2.6% | ±0.8 | - |

<details><summary>Deck lists</summary>

**Grass: Hydrapple ex / Meganium** (70.3%)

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
# Trainer (24)
3 Boss's Orders
4 Bug Catching Set
3 Forest of Vitality
1 Judge
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
15 Basic Grass Energy
```

**Colorless: Mega Lopunny ex / Dudunsparce** (59.5%)

```
# Pokemon (19)
3 Buneary [me2-83]
3 Dudunsparce
2 Dunsparce [sv9-120]
1 Dunsparce [sv8pt5-79]
1 Fan Rotom
2 Lillie's Clefairy ex
2 Mega Froslass ex
2 Mega Lopunny ex
1 Meowth ex
2 Snorunt [me2pt5-46]
# Trainer (33)
2 Air Balloon [me2pt5-181]
2 Battle Cage
4 Boss's Orders
4 Buddy-Buddy Poffin
3 Hilda
4 Lillie's Determination
1 Night Stretcher
4 Poké Pad
1 Special Red Card
4 Ultra Ball
4 Wally's Compassion
# Energy (8)
5 Basic Water Energy
1 Enriching Energy
2 Mist Energy
```

**Psychic: Alakazam_Dudunsparce (online-6aea285/00)** (59.0%)

```
# Pokemon (18)
4 Abra [me1-54]
3 Alakazam [mep-3]
2 Dudunsparce
2 Dunsparce [sv9-120]
1 Fezandipiti ex
1 Genesect [sv6pt5-40]
4 Kadabra [me1-55]
1 Shaymin [sv10-10]
# Trainer (36)
2 Air Balloon [me2pt5-181]
4 Battle Cage
3 Boss's Orders
4 Buddy-Buddy Poffin
4 Dawn
2 Enhanced Hammer
1 Eri
4 Hilda
1 Lana's Aid
1 Lucky Helmet
1 Night Stretcher
3 Poké Pad
3 Rare Candy
1 Sacred Ash
1 Special Red Card
1 Tool Scrapper [me2pt5-212]
# Energy (6)
1 Basic Psychic Energy [sv3pt5-207]
1 Enriching Energy
4 Telepathic Psychic Energy
```

**Water: Mega Froslass ex / Mega Lopunny ex** (57.1%)

```
# Pokemon (13)
2 Buneary [me2-83]
2 Dudunsparce
1 Dunsparce [sv9-120]
1 Dunsparce [sv8pt5-79]
1 Fan Rotom
2 Mega Froslass ex
2 Mega Lopunny ex
2 Snorunt [me2pt5-46]
# Trainer (33)
2 Air Balloon [me2pt5-181]
4 Boss's Orders
1 Brock's Scouting
4 Buddy-Buddy Poffin
4 Hilda
4 Lillie's Determination
2 Night Stretcher
4 Poké Pad
2 Special Red Card
4 Ultra Ball
2 Wally's Compassion
# Energy (14)
9 Basic Water Energy
1 Enriching Energy
4 Mist Energy
```

**Dragon: Dragapult (online-6aea6ad/00)** (41.9%)

```
# Pokemon (20)
2 Budew [me2pt5-16]
3 Dragapult ex
4 Drakloak
4 Dreepy
1 Dudunsparce
1 Dudunsparce ex
1 Dunsparce [sv8pt5-79]
1 Fezandipiti ex
1 Meowth ex
2 Munkidori
# Trainer (32)
3 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
4 Crushing Hammer [me3-71]
1 Judge
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Rosa's Encouragement
3 Ultra Ball
1 Unfair Stamp
# Energy (8)
2 Basic Darkness Energy [sv6pt5-98]
3 Basic Fire Energy
3 Basic Psychic Energy [sv3pt5-207]
```

**Darkness: N_s_Zoroark (online-6aea6ad/00)** (39.6%)

```
# Pokemon (18)
1 Budew [me2pt5-16]
1 Fezandipiti ex
1 Lillie's Clefairy ex
1 Meowth ex
2 Munkidori
1 N's Reshiram
1 N's Zekrom [me2pt5-155]
4 N's Zoroark ex
4 N's Zorua
1 Pecharunt ex
1 Tatsugiri
# Trainer (34)
2 Binding Mochi
1 Black Belt's Training
3 Boss's Orders
3 Buddy-Buddy Poffin
2 Cyrano
1 Hero's Cape
1 Janine's Secret Art
1 Judge
4 Lillie's Determination
2 N's Castle
3 N's PP Up
2 Night Stretcher
4 Poké Pad
1 Special Red Card
1 Team Rocket's Watchtower
3 Ultra Ball
# Energy (8)
8 Basic Darkness Energy [sv6pt5-98]
```

**Lightning: Kilowattrel / Snorlax** (5.6%)

```
# Pokemon (11)
4 Kilowattrel [sv6-76]
3 Snorlax [me55-119]
4 Wattrel [sv6-75]
# Trainer (34)
4 Amarys
3 Celebratory Fanfare
4 Energy Search
3 Fossil Quarry
4 Hand Trimmer
4 Hassel
1 Max Rod
4 Powerglass
4 Rescue Board [sv6-225]
3 Surfer
# Energy (15)
15 Basic Lightning Energy
```

**Metal: Hop's Corviknight / Delcatty** (2.6%)

```
# Pokemon (23)
4 Aipom [me2-78]
2 Ambipom [me2-79]
4 Delcatty [me2pt5-166]
2 Hop's Corviknight
3 Hop's Corvisquire
4 Hop's Rookidee
4 Skitty [me2pt5-165]
# Trainer (36)
4 Adversity Policy
1 Amulet of Hope
1 Emcee's Hype [dlr-92]
4 Emma
4 Energy Coin
2 Fennel
4 Forest of Vitality
2 Hilda
4 Jacinthe
2 Levincia
1 Lively Stadium
3 Redeemable Ticket
4 Surfing Beach [me1-129]
# Energy (1)
1 Basic Metal Energy [sv6pt5-99]
```

</details>

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| elite: Hydrapple ex / Meganium | 0.0% | 14.5% | Hydrapple ex / Meganium |
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00); Mega_Rayquaza (online-6aea3ff/00) |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01); Dragapult (online-6aea6ad/00) |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00); Basic_Box (online-6ae901a/00) |
| Slowking | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00); Slowking (online-6aea6ad/00) |
| elite: Talonflame ex / Mega Kangaskhan ex | 0.0% | 4.2% | Talonflame ex / Mega Kangaskhan ex; Talonflame ex / Mega Kangaskhan ex |
| elite: Mega Froslass ex / Mega Lopunny ex | 0.0% | 4.2% | Mega Froslass ex / Mega Lopunny ex; Mega Froslass ex / Mega Lopunny ex |
| Ogerpon_Meganium_Hydrapple | 3.9% | 4.2% | Ogerpon_Meganium_Hydrapple (online-6aea285/00); Ogerpon_Meganium_Hydrapple (online-6aea3ff/00); Ogerpon_Meganium_Hydrapple (online-6ae901a/01) |
| Alakazam_Dudunsparce | 3.8% | 4.1% | Alakazam_Dudunsparce (online-6aea285/00); Alakazam_Dudunsparce (online-6ae901a/00); Alakazam_Dudunsparce (online-6aea6ad/00) |
| Talonflame_Dusknoir | 3.2% | 3.4% | Talonflame_Dusknoir (online-6aea285/00); Talonflame_Dusknoir (online-6ae901a/00); Talonflame_Dusknoir (online-6aea6ad/00) |
| Dhelmise | 3.0% | 3.3% | Dhelmise (online-6aea285/00); Dhelmise (online-6ae901a/00); Dhelmise (online-6aea6ad/00) |
| N_s_Zoroark | 2.8% | 3.1% | N_s_Zoroark (online-6aea285/00); N_s_Zoroark (online-6ae901a/00); N_s_Zoroark (online-6aea6ad/00) |
| Dragapult_Dudunsparce | 2.8% | 3.0% | Dragapult_Dudunsparce (online-6aea285/00); Dragapult_Dudunsparce (online-6ae901a/00); Dragapult_Dudunsparce (online-6a87237/04) |
| Lopunny_Dudunsparce | 2.6% | 2.9% | Lopunny_Dudunsparce (online-6aea285/00); Lopunny_Dudunsparce (online-6a87237/06); Lopunny_Dudunsparce (online-6aea6ad/05) |
| Crustle | 2.4% | 2.5% | Crustle (online-6aea285/00); Crustle (online-6aea6ad/00); Crustle (584/04) |
| Mega_Excadrill | 2.4% | 2.5% | Mega_Excadrill (online-6ae901a/00); Mega_Excadrill (online-6af06b6/00); Mega_Excadrill (580/05) |
| Mega_Lucario | 2.3% | 2.4% | Mega_Lucario (online-6aea285/00); Mega_Lucario (online-6a87237/03); Mega_Lucario (online-6af1132/02) |
| elite: Mega Lopunny ex / Dudunsparce | 0.0% | 2.1% | Mega Lopunny ex / Dudunsparce |
| Festival_Lead | 1.9% | 2.1% | Festival_Lead (online-6aea6ad/00); Festival_Lead (online-6aea3ff/00); Festival_Lead (579/03) |
| Dragapult_Blaziken | 1.8% | 2.0% | Dragapult_Blaziken (606/01); Dragapult_Blaziken (online-6aea285/00); Dragapult_Blaziken (online-6ae901a/00) |
| Greninja | 1.7% | 1.8% | Greninja (online-6aea285/00); Greninja (online-6ae901a/00); Greninja (online-6af06b6/00) |
| Rocket_s_Honchkrow | 1.7% | 1.8% | Rocket_s_Honchkrow (online-6aea285/00); Rocket_s_Honchkrow (online-6af06b6/00); Rocket_s_Honchkrow (584/02) |
| Sharpedo_Toxtricity | 1.6% | 1.7% | Sharpedo_Toxtricity (online-6aea285/00); Sharpedo_Toxtricity (online-6ae901a/00); Sharpedo_Toxtricity (581/03) |

## Verification (fresh seeds, real field, every pilot)

17 decks, 44 min; achieved search games per deck and pilot: 512-512 (target 512; a search mode counts in the conservative score from 128 games). Conservative = min over pilots/modes of the 95% lower bound - dead-card penalty.

| # | deck | role | conservative | P0 net | P0 search (n) | P1 net | P1 search (n) | flags |
|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | built | 66.3% | 68.2% ±1.9 | 71.6% ±3.7 (n=512) | 68.4% ±1.9 | 76.7% ±3.5 (n=512) |  |
| 2 | Hydrapple ex / Meganium | built | 63.3% | 65.3% ±1.7 | 70.8% ±3.4 (n=512) | 65.0% ±1.8 | 71.7% ±3.1 (n=512) |  |
| 3 | Hydrapple ex / Meganium | built | 62.7% | 64.6% ±1.9 | 67.7% ±3.7 (n=512) | 64.7% ±1.9 | 72.6% ±3.8 (n=512) |  |
| 4 | Hydrapple ex / Meganium | built | 61.6% | 64.9% ±1.9 | 67.9% ±3.9 (n=512) | 63.5% ±1.9 | 69.5% ±3.7 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 5 | Ogerpon_Meganium_Hydrapple (online-6ae901a/0 | seed | 61.1% | 66.0% ±2.0 | 69.3% ±3.8 (n=512) | 63.1% ±2.0 | 71.3% ±3.8 (n=512) |  |
| 6 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 61.0% | 64.0% ±2.0 | 65.6% ±3.9 (n=512) | 63.0% ±2.0 | 70.5% ±4.0 (n=512) |  |
| 7 | Hydrapple ex / Meganium | built | 58.2% | 61.9% ±2.0 | 70.4% ±3.8 (n=512) | 60.2% ±2.0 | 70.7% ±4.0 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 8 | Hydrapple ex / Meganium | built | 58.0% | 61.3% ±2.0 | 63.0% ±4.0 (n=512) | 60.0% ±1.9 | 66.8% ±4.0 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 9 | Alakazam / Dudunsparce | built | 57.3% | 60.1% ±1.8 | 64.0% ±3.7 (n=512) | 59.3% ±2.0 | 67.3% ±3.8 (n=512) |  |
| 10 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 56.9% | 58.8% ±1.9 | 65.9% ±3.5 (n=512) | 60.3% ±1.9 | 66.0% ±3.8 (n=512) |  |
| 11 | Mega_Rayquaza (online-6a87237/01) | meta | 52.6% | 56.6% ±1.9 | 65.8% ±3.6 (n=512) | 54.6% ±2.0 | 66.9% ±3.7 (n=512) |  |
| 12 | Alakazam_Dudunsparce (online-6aea6ad/00) | seed | 51.0% | 55.7% ±1.8 | 58.5% ±3.7 (n=512) | 53.0% ±1.9 | 59.2% ±3.7 (n=512) |  |
| 13 | Lopunny_Dudunsparce (online-6aea6ad/05) | seed | 50.2% | 56.2% ±2.0 | 65.4% ±3.7 (n=512) | 52.2% ±2.0 | 59.1% ±3.9 (n=512) |  |
| 14 | Mega Lopunny ex / Dudunsparce | built | 46.9% | 58.9% ±1.9 | 70.4% ±3.9 (n=512) | 48.9% ±2.0 | 61.2% ±3.9 (n=512) |  |
| 15 | Erika's Vileplume ex / Shuckle | new | 0.8% | 3.1% ±0.7 | 4.5% ±1.8 (n=512) | 1.3% ±0.5 | 2.4% ±1.6 (n=512) |  |
| 16 | Kilowattrel / Snorlax | new | 0.7% | 3.8% ±0.8 | 3.3% ±1.7 (n=512) | 1.4% ±0.6 | 2.2% ±1.4 (n=512) |  |
| 17 | Wailord | new | 0.6% | 3.0% ±0.7 | 2.6% ±1.5 (n=512) | 2.9% ±0.7 | 2.1% ±1.5 (n=512) |  |

## Built minus seed (paired: same opponents, deals and seats; per pilot)

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | +2.2 [-0.4, +4.9] | +2.3 [-2.7, +7.3] n=512 | +5.3 [+2.6, +8.1] | +5.5 [+0.1, +10.8] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | -0.7 [-3.2, +1.9] | +1.5 [-3.4, +6.4] n=512 | +2.0 [-0.6, +4.6] | +0.5 [-4.5, +5.4] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | -1.1 [-3.8, +1.5] | -1.5 [-6.9, +3.9] n=512 | +0.5 [-2.2, +3.1] | -1.7 [-7.4, +3.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | -1.5 [-4.1, +1.2] | -1.7 [-6.9, +3.6] n=512 | +1.7 [-1.0, +4.3] | +1.3 [-3.9, +6.5] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | -4.1 [-6.8, -1.4] | +1.0 [-4.2, +6.3] n=512 | -2.8 [-5.6, -0.0] | -0.6 [-6.1, +4.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (online-6 | -4.7 [-7.4, -2.0] | -6.4 [-11.8, -1.0] n=512 | -3.1 [-5.9, -0.4] | -4.5 [-9.9, +1.0] n=512 | **WORSE than seed** |
| Mega Lopunny ex / Dudunsparce | Lopunny_Dudunsparce (online-6aea6ad/ | +2.6 [+0.0, +5.3] | +5.0 [+0.1, +9.9] n=512 | -3.3 [-6.1, -0.5] | +2.1 [-3.3, +7.6] n=512 | **not shown** |
| Alakazam / Dudunsparce | Alakazam_Dudunsparce (online-6aea6ad | +4.5 [+2.0, +6.9] | +5.5 [+0.6, +10.5] n=512 | +6.3 [+3.7, +8.8] | +8.1 [+3.3, +13.0] n=512 | **IMPROVEMENT (all pilots)** |

## Best new decks (built from scratch, no tournament ancestor)

Scratch islands are protected (they never receive tournament-derived decks), so these are the builder's own ideas. 'off-meta' = none of the main Pokemon is the core of a meta archetype. Judged against the same real field; the top ones are also in the verification table (role 'new').

| # | deck | off-meta | win vs field | win vs meta only | conservative | best matchups | worst matchups |
|---|---|---|---|---|---|---|---|
| 37 | Kilowattrel / Snorlax | yes | 5.6% ±1.3 | 5.9% ±1.0 | 0.7% | Slowking (584/01) 20%, Dragapult_Blaziken 16%, Slowking (online-6 14% | Mega Lopunny ex /  2%, Talonflame ex / Me 2%, Talonflame ex / Me 2% |
| 38 | Erika's Vileplume ex / Shuckle | yes | 4.8% ±1.0 | 5.7% ±1.0 | 0.8% | Slowking (online-6 28%, Slowking (online-6 25%, Dragapult_Dudunspa 16% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Froslass ex / 2% |
| 39 | Wailord | yes | 4.1% ±0.9 | 4.8% ±0.9 | 0.6% | Crustle (online-6a 40%, Dragapult_Dudunspa 16%, Slowking (online-6 12% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Froslass ex / 2% |
| 40 | Hop's Corviknight / Delcatty | yes | 2.6% ±0.8 | 2.9% ±0.8 | - | Dragapult (online- 8%, Dragapult_Dudunspa 8%, Dragapult (578/01) 6% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Froslass ex / 2% |
| 41 | Mega Audino ex / Nosepass | yes | 2.5% ±0.8 | 2.6% ±0.7 | - | Dragapult (online- 6%, Talonflame_Dusknoi 5%, N_s_Zoroark (onlin 5% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Froslass ex / 2% |
| 42 | Heliolisk / Meowth ex | yes | 2.4% ±0.8 | 2.6% ±0.7 | - | Dragapult (578/01) 6%, Talonflame_Dusknoi 6%, Talonflame_Dusknoi 6% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Froslass ex / 2% |
| 43 | Cinccino / Ho-Oh | yes | 2.2% ±0.8 | 2.2% ±0.7 | - | Dragapult (online- 4%, N_s_Zoroark (onlin 4%, Mega_Excadrill (on 4% | Hydrapple ex / Meg 2%, Mega Froslass ex / 2%, Mega Lopunny ex /  2% |

### New: Kilowattrel / Snorlax (#37, 5.6% vs field)

```
# Pokemon (11)
4 Kilowattrel [sv6-76]
3 Snorlax [me55-119]
4 Wattrel [sv6-75]
# Trainer (34)
4 Amarys
3 Celebratory Fanfare
4 Energy Search
3 Fossil Quarry
4 Hand Trimmer
4 Hassel
1 Max Rod
4 Powerglass
4 Rescue Board [sv6-225]
3 Surfer
# Energy (15)
15 Basic Lightning Energy
```

### New: Erika's Vileplume ex / Shuckle (#38, 4.8% vs field)

```
# Pokemon (15)
2 Erika's Gloom
4 Erika's Oddish
4 Erika's Vileplume ex
2 Farfetch'd
3 Shuckle
# Trainer (31)
4 Air Balloon [zsv10pt5-79]
4 Antique Plume Fossil
4 Celebratory Fanfare
4 Cheren
3 Dark Bell
4 Ethan's Adventure
3 Harlequin
4 Nighttime Mine
1 Prime Catcher
# Energy (14)
14 Basic Grass Energy
```

### New: Wailord (#39, 4.1% vs field)

```
# Pokemon (7)
3 Wailmer [me5-15]
4 Wailord
# Trainer (41)
4 Aarune
4 Air Balloon [me2pt5-181]
4 Boxed Order
4 Crushing Hammer [me5-105]
4 Dusk Ball
4 Jumbo Ice Cream [me4-109]
4 Lillie's Determination
4 Premium Power Pro
2 Rescue Board [sv8pt5-126]
2 Rosa's Encouragement
1 Sparkling Crystal
4 Tool Scrapper [me2pt5-212]
# Energy (12)
12 Basic Water Energy
```

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 0 (human) | 70.3% | ±2.5 | 72.0% ±1.9 | 3024 | 66.3% |  |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 66.8% | ±1.4 | 69.5% ±1.7 | 4032 | 63.3% |  |
| 3 | Hydrapple ex / Meganium | human | 0 (human) | 65.9% | ±2.6 | 68.6% ±2.0 | 3024 | 61.6% | thin line 1 Applin -> 2 Dipplin |
| 4 | Ogerpon_Meganium_Hydrapple (online-6aea285/00) | meta list | -1 (meta) | 65.4% | ±2.0 | 68.1% ±1.7 | 4032 | 61.0% |  |
| 5 | Hydrapple ex / Meganium | human | 0 (human) | 63.9% | ±2.6 | 68.2% ±2.0 | 3024 | 62.7% |  |
| 6 | Hydrapple ex / Meganium | human | 0 (human) | 63.4% | ±2.6 | 67.2% ±2.0 | 3024 | 58.2% | thin line 1 Applin -> 2 Dipplin |
| 7 | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 62.6% | ±1.9 | 68.5% ±1.7 | 4032 | 61.1% |  |
| 8 | Hydrapple ex / Meganium | human | 0 (human) | 61.9% | ±2.6 | 66.6% ±2.0 | 3024 | 58.0% | thin line 1 Applin -> 2 Dipplin |
| 9 | Crustle (584/04) | human seed | 6 (human) | 61.8% | ±1.8 | 65.3% ±1.4 | 4032 |  |  |
| 10 | Mega Lopunny ex / Dudunsparce | human | 4 (human) | 59.5% | ±2.6 | 63.5% ±2.1 | 3024 | 46.9% |  |
| 11 | Alakazam_Dudunsparce (online-6aea285/00) | meta list | -1 (meta) | 59.0% | ±1.9 | 59.5% ±1.6 | 4032 | 56.9% |  |
| 12 | Alakazam / Dudunsparce | human | 2 (human) | 58.8% | ±2.6 | 62.1% ±1.9 | 3024 | 57.3% |  |
| 13 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 58.7% | ±2.4 | 62.5% ±1.6 | 3024 |  |  |
| 14 | Dudunsparce / Mega Lopunny ex | human | 4 (human) | 58.6% | ±2.6 | 64.1% ±2.1 | 3024 |  |  |
| 15 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 58.1% | ±1.9 | 65.1% ±1.7 | 4032 |  |  |
| 16 | Mega Lopunny ex / Dudunsparce | human | 4 (human) | 57.9% | ±2.6 | 63.0% ±2.1 | 3024 |  |  |
| 17 | Alakazam / Dudunsparce | human | 2 (human) | 57.6% | ±2.5 | 59.7% ±1.9 | 3024 |  |  |
| 18 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 57.3% | ±1.9 | 64.1% ±1.6 | 4032 | 52.6% |  |
| 19 | Mega Froslass ex / Mega Lopunny ex | human | 4 (human) | 57.1% | ±2.0 | 61.2% ±1.8 | 4032 |  |  |
| 20 | Mega_Rayquaza (online-6aea3ff/00) | human seed | 0 (human) | 56.2% | ±1.9 | 62.2% ±1.7 | 4032 |  |  |
| 21 | Alakazam / Dudunsparce | human | 2 (human) | 55.3% | ±2.6 | 59.6% ±1.9 | 3024 |  |  |
| 22 | Lopunny_Dudunsparce (online-6aea6ad/05) | human seed | 4 (human) | 54.9% | ±1.9 | 61.6% ±1.8 | 4032 | 50.2% |  |
| 23 | Alakazam_Dudunsparce (online-6aea6ad/00) | human seed | 2 (human) | 54.2% | ±1.9 | 57.2% ±1.6 | 4032 | 51.0% |  |
| 24 | Talonflame_Dusknoir (online-6aea6ad/00) | human seed | 4 (human) | 53.8% | ±2.0 | 56.3% ±1.7 | 4032 |  |  |
| 25 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 50.9% | ±2.6 | 57.1% ±2.1 | 3024 |  |  |
| 26 | Talonflame_Dusknoir (online-6aea285/00) | meta list | -1 (meta) | 49.8% | ±2.0 | 53.0% ±1.7 | 4032 |  |  |
| 27 | Dhelmise (online-6aea6ad/00) | human seed | 6 (human) | 48.4% | ±1.8 | 55.8% ±1.7 | 4032 |  |  |
| 28 | Dhelmise (online-6aea285/00) | meta list | -1 (meta) | 48.2% | ±1.9 | 53.1% ±1.6 | 4032 |  |  |
| 29 | Dragapult (online-6aea6ad/00) | human seed | 2 (human) | 41.9% | ±1.9 | 45.6% ±1.8 | 4032 |  |  |
| 30 | N_s_Zoroark (online-6aea6ad/00) | human seed | 0 (human) | 39.6% | ±1.8 | 45.0% ±1.8 | 4032 |  |  |
| 31 | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 2 (human) | 37.9% | ±1.9 | 41.8% ±1.8 | 4032 |  |  |
| 32 | Basic_Box (online-6ae901a/00) | human seed | 4 (human) | 32.7% | ±1.7 | 37.7% ±1.7 | 4032 |  |  |
| 33 | Dragapult (578/01) | meta list | -1 (meta) | 32.6% | ±1.9 | 35.1% ±1.7 | 4032 |  |  |
| 34 | Basic_Box (582/01) | meta list | -1 (meta) | 31.2% | ±1.6 | 36.3% ±1.7 | 4032 |  |  |
| 35 | Slowking (584/01) | meta list | -1 (meta) | 12.3% | ±1.1 | 15.0% ±1.2 | 4032 |  |  |
| 36 | Slowking (online-6aea6ad/00) | human seed | 6 (human) | 9.9% | ±1.0 | 12.1% ±1.1 | 4032 |  |  |
| 37 | Kilowattrel / Snorlax | scratch | 3 (scratch) | 5.6% | ±1.3 | 5.9% ±1.0 | 3024 | 0.7% |  |
| 38 | Erika's Vileplume ex / Shuckle | scratch | 5 (scratch) | 4.8% | ±1.0 | 5.7% ±1.0 | 3024 | 0.8% |  |
| 39 | Wailord | scratch | 1 (scratch) | 4.1% | ±0.9 | 4.8% ±0.9 | 3024 | 0.6% |  |
| 40 | Hop's Corviknight / Delcatty | scratch | 7 (scratch) | 2.6% | ±0.8 | 2.9% ±0.8 | 3024 |  |  |
| 41 | Mega Audino ex / Nosepass | scratch | 1 (scratch) | 2.5% | ±0.8 | 2.6% ±0.7 | 3024 |  |  |
| 42 | Heliolisk / Meowth ex | scratch | 1 (scratch) | 2.4% | ±0.8 | 2.6% ±0.7 | 3024 |  |  |
| 43 | Cinccino / Ho-Oh | scratch | 3 (scratch) | 2.2% | ±0.8 | 2.2% ±0.7 | 3024 |  |  |

## List sanity: 3 of 43 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Hydrapple ex / Meganium (#3): thin line 1 Applin -> 2 Dipplin
- Hydrapple ex / Meganium (#6): thin line 1 Applin -> 2 Dipplin
- Hydrapple ex / Meganium (#8): thin line 1 Applin -> 2 Dipplin

Built decks by origin: {'human': 16, 'scratch': 7}

### 1. Hydrapple ex / Meganium  (human, island 0)

final win 70.3% ±2.5; {'type_name': 'Grass', 'energy': 15, 'pokemon': 21, 'trainers': 24, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 72%, Mega_Rayquaza (online-6a 60%, Mega_Rayquaza (online-6a 74%, Dragapult (578/01) 82%, Dragapult (581/01) 86%, Dragapult (online-6aea6a 80%, Basic_Box (582/01) 92%, Basic_Box (online-6aea28 82%, Basic_Box (online-6ae901 84%, Slowking (584/01) 96%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 96%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 46%, Alakazam_Dudunsparce (on 34%, Alakazam_Dudunsparce (on 64%, Alakazam_Dudunsparce (on 40%, Talonflame_Dusknoir (onl 51%, Talonflame_Dusknoir (onl 64%, Talonflame_Dusknoir (onl 60%, Dhelmise (online-6aea285 62%, Dhelmise (online-6ae901a 84%, Dhelmise (online-6aea6ad 90%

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
# Trainer (24)
3 Boss's Orders
4 Bug Catching Set
3 Forest of Vitality
1 Judge
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
15 Basic Grass Energy
```

### 2. Hydrapple ex / Meganium  (human, island 0)

final win 66.8% ±1.4; {'type_name': 'Grass', 'energy': 14, 'pokemon': 21, 'trainers': 25, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 71%, Mega_Rayquaza (online-6a 56%, Mega_Rayquaza (online-6a 67%, Dragapult (578/01) 72%, Dragapult (581/01) 78%, Dragapult (online-6aea6a 73%, Basic_Box (582/01) 89%, Basic_Box (online-6aea28 86%, Basic_Box (online-6ae901 88%, Slowking (584/01) 96%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 97%, Ogerpon_Meganium_Hydrapp 48%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 69%, Alakazam_Dudunsparce (on 38%, Alakazam_Dudunsparce (on 62%, Alakazam_Dudunsparce (on 47%, Talonflame_Dusknoir (onl 60%, Talonflame_Dusknoir (onl 53%, Talonflame_Dusknoir (onl 53%, Dhelmise (online-6aea285 66%, Dhelmise (online-6ae901a 80%, Dhelmise (online-6aea6ad 83%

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
# Trainer (25)
3 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (14)
14 Basic Grass Energy
```

### 3. Hydrapple ex / Meganium  (human, island 0)

final win 63.9% ±2.6; {'type_name': 'Grass', 'energy': 15, 'pokemon': 20, 'trainers': 25, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 66%, Mega_Rayquaza (online-6a 74%, Mega_Rayquaza (online-6a 66%, Dragapult (578/01) 74%, Dragapult (581/01) 76%, Dragapult (online-6aea6a 70%, Basic_Box (582/01) 88%, Basic_Box (online-6aea28 84%, Basic_Box (online-6ae901 80%, Slowking (584/01) 94%, Slowking (online-6ae901a 92%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 52%, Ogerpon_Meganium_Hydrapp 54%, Ogerpon_Meganium_Hydrapp 42%, Alakazam_Dudunsparce (on 32%, Alakazam_Dudunsparce (on 58%, Alakazam_Dudunsparce (on 42%, Talonflame_Dusknoir (onl 74%, Talonflame_Dusknoir (onl 60%, Talonflame_Dusknoir (onl 60%, Dhelmise (online-6aea285 58%, Dhelmise (online-6ae901a 78%, Dhelmise (online-6aea6ad 76%

```
# Pokemon (20)
2 Applin [sv6-17]
2 Bayleef [me1-9]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
2 Meowth ex
1 Tapu Bulu
4 Teal Mask Ogerpon ex
# Trainer (25)
3 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
4 Lillie's Determination
2 Night Stretcher
2 Poké Pad
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
14 Basic Grass Energy
1 Basic Lightning Energy
```

### 4. Hydrapple ex / Meganium  (human, island 0)

final win 65.9% ±2.6; {'type_name': 'Grass', 'energy': 12, 'pokemon': 20, 'trainers': 28, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01); sanity: thin line 1 Applin -> 2 Dipplin

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 1 Tapu Bulu

per opponent: Mega_Rayquaza (online-6a 64%, Mega_Rayquaza (online-6a 70%, Mega_Rayquaza (online-6a 68%, Dragapult (578/01) 68%, Dragapult (581/01) 82%, Dragapult (online-6aea6a 70%, Basic_Box (582/01) 86%, Basic_Box (online-6aea28 80%, Basic_Box (online-6ae901 84%, Slowking (584/01) 98%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 96%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 42%, Ogerpon_Meganium_Hydrapp 50%, Alakazam_Dudunsparce (on 28%, Alakazam_Dudunsparce (on 54%, Alakazam_Dudunsparce (on 52%, Talonflame_Dusknoir (onl 61%, Talonflame_Dusknoir (onl 64%, Talonflame_Dusknoir (onl 59%, Dhelmise (online-6aea285 66%, Dhelmise (online-6ae901a 84%, Dhelmise (online-6aea6ad 74%

```
# Pokemon (20)
1 Applin [sv6-17]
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
# Trainer (28)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
2 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
3 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (12)
12 Basic Grass Energy
```

### 5. Hydrapple ex / Meganium  (human, island 0)

final win 63.4% ±2.6; {'type_name': 'Grass', 'energy': 11, 'pokemon': 21, 'trainers': 28, 'rule_box': 10, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01); sanity: thin line 1 Applin -> 2 Dipplin

key cards: 4 Teal Mask Ogerpon ex, 3 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 1 Tapu Bulu

per opponent: Mega_Rayquaza (online-6a 72%, Mega_Rayquaza (online-6a 70%, Mega_Rayquaza (online-6a 64%, Dragapult (578/01) 70%, Dragapult (581/01) 70%, Dragapult (online-6aea6a 60%, Basic_Box (582/01) 86%, Basic_Box (online-6aea28 88%, Basic_Box (online-6ae901 82%, Slowking (584/01) 96%, Slowking (online-6ae901a 96%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 60%, Ogerpon_Meganium_Hydrapp 40%, Ogerpon_Meganium_Hydrapp 52%, Alakazam_Dudunsparce (on 34%, Alakazam_Dudunsparce (on 34%, Alakazam_Dudunsparce (on 38%, Talonflame_Dusknoir (onl 49%, Talonflame_Dusknoir (onl 45%, Talonflame_Dusknoir (onl 66%, Dhelmise (online-6aea285 62%, Dhelmise (online-6ae901a 76%, Dhelmise (online-6aea6ad 80%

```
# Pokemon (21)
1 Applin [sv6-17]
2 Bayleef [me1-9]
1 Celebi [me1-12]
2 Chikorita [me2pt5-8]
2 Dipplin [sv8pt5-10]
1 Fezandipiti ex
2 Hydrapple ex
2 Meganium [me1-10]
3 Meowth ex
1 Tapu Bulu
4 Teal Mask Ogerpon ex
# Trainer (28)
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
2 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
3 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (11)
11 Basic Grass Energy
```

### 6. Hydrapple ex / Meganium  (human, island 0)

final win 61.9% ±2.6; {'type_name': 'Grass', 'energy': 11, 'pokemon': 20, 'trainers': 29, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01); sanity: thin line 1 Applin -> 2 Dipplin

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 1 Tapu Bulu

per opponent: Mega_Rayquaza (online-6a 68%, Mega_Rayquaza (online-6a 68%, Mega_Rayquaza (online-6a 60%, Dragapult (578/01) 72%, Dragapult (581/01) 80%, Dragapult (online-6aea6a 68%, Basic_Box (582/01) 94%, Basic_Box (online-6aea28 82%, Basic_Box (online-6ae901 80%, Slowking (584/01) 98%, Slowking (online-6ae901a 90%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 42%, Ogerpon_Meganium_Hydrapp 40%, Ogerpon_Meganium_Hydrapp 40%, Alakazam_Dudunsparce (on 36%, Alakazam_Dudunsparce (on 44%, Alakazam_Dudunsparce (on 54%, Talonflame_Dusknoir (onl 64%, Talonflame_Dusknoir (onl 58%, Talonflame_Dusknoir (onl 56%, Dhelmise (online-6aea285 54%, Dhelmise (online-6ae901a 94%, Dhelmise (online-6aea6ad 72%

```
# Pokemon (20)
1 Applin [sv6-17]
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
# Trainer (29)
2 Boss's Orders
1 Briar
4 Bug Catching Set
4 Forest of Vitality
1 Judge
2 Lana's Aid
4 Lillie's Determination
2 Night Stretcher
3 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (11)
11 Basic Grass Energy
```
