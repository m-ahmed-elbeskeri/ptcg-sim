# Deck builder report: vast_next5_u12373_r0

- builder pilot: `py/python/train/runs/vast_next5/day_snapshot.pt` (update 12373), raw policy both seats for search / final screening
- verification: off
- search: 12 generations, 47.6 min, 1,231,488 games, 2541 decks evaluated
- objective (search): weighted mean - 0.5 * weighted std over field matchups - 0.04 x dead copies

## Best deck per type

One deck per type (the type of its main attacker), whatever its origin; win rate vs the real meta field from the final evaluation. Lists: `decks/built/vast_next5_u12373/vast_next5_u12373_r0/best_by_type/`.

| type | deck | origin | win vs field | 95% CI | verified (worst pilot) |
|---|---|---|---|---|---|
| Grass | Hydrapple ex / Meganium | human | 68.2% | ±1.8 | - |
| Colorless | Talonflame ex / Mega Kangaskhan ex | human | 63.9% | ±1.5 | - |
| Water | Mega Froslass ex / Mega Lopunny ex | human | 60.0% | ±1.9 | - |
| Psychic | Alakazam_Dudunsparce (online-6aea285/00) | meta list | 59.9% | ±1.5 | - |
| Dragon | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 39.0% | ±1.5 | - |
| Darkness | N_s_Zoroark (online-6aea6ad/00) | human seed | 38.9% | ±1.5 | - |
| Fire | Fletchinder / Tornadus | scratch | 2.1% | ±0.6 | - |

<details><summary>Deck lists</summary>

**Grass: Hydrapple ex / Meganium** (68.2%)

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
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
2 Lana's Aid
4 Lillie's Determination
1 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
15 Basic Grass Energy
```

**Colorless: Talonflame ex / Mega Kangaskhan ex** (63.9%)

```
# Pokemon (14)
2 Ethan's Ho-Oh ex
2 Latias ex
4 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (29)
2 Adventure Lantern
2 Boss's Orders
2 Crispin
4 Cyrano
4 Energy Switch [me1-115]
1 Hero's Cape
2 Judge
4 Legendary Pyroduct
3 Lillie's Determination
1 Switch
4 Ultra Ball
# Energy (17)
12 Basic Fire Energy
5 Basic Lightning Energy
```

**Water: Mega Froslass ex / Mega Lopunny ex** (60.0%)

```
# Pokemon (17)
2 Buneary [me2-83]
2 Dudunsparce
2 Dunsparce [sv9-120]
1 Dunsparce [sv8pt5-79]
1 Fan Rotom
1 Lillie's Clefairy ex
2 Mega Froslass ex
2 Mega Lopunny ex
1 Meowth ex
3 Snorunt [me2pt5-46]
# Trainer (32)
2 Air Balloon [me2pt5-181]
3 Battle Cage
4 Boss's Orders
4 Buddy-Buddy Poffin
4 Hilda
4 Lillie's Determination
4 Poké Pad
4 Ultra Ball
3 Wally's Compassion
# Energy (11)
6 Basic Water Energy
1 Enriching Energy
3 Mist Energy
1 Nitro Fire Energy [me4-86]
```

**Psychic: Alakazam_Dudunsparce (online-6aea285/00)** (59.9%)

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

**Dragon: Dragapult_Dudunsparce (online-6a87237/04)** (39.0%)

```
# Pokemon (21)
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
# Trainer (30)
3 Boss's Orders
4 Buddy-Buddy Poffin
2 Crispin
1 Judge
4 Lillie's Determination
3 Night Stretcher
4 Poké Pad
2 Risky Ruins
1 Rosa's Encouragement
1 Special Red Card
4 Ultra Ball
1 Unfair Stamp
# Energy (9)
3 Basic Darkness Energy [sv6pt5-98]
3 Basic Fire Energy
3 Basic Psychic Energy [sv3pt5-207]
```

**Darkness: N_s_Zoroark (online-6aea6ad/00)** (38.9%)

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

**Fire: Fletchinder / Tornadus** (2.1%)

```
# Pokemon (13)
1 Castform Sunny Form
3 Fletchinder [me3-13]
4 Fletchling [sv7-121]
1 Jangmo-o [me55-110]
1 Miraidon ex [sv5-122]
3 Tornadus [rsv10pt5-78]
# Trainer (31)
4 Battle Cage
4 Gravity Gemstone
3 Judge
1 Miracle Headset
4 Morty's Conviction
2 Occa Berry
2 Potion
2 Rare Candy
2 Super Potion
4 Team Rocket's Great Ball
3 Team Rocket's Watchtower
# Energy (16)
15 Basic Fire Energy
1 Basic Lightning Energy
```

</details>

## Field = the real online meta (online 2026-11-07..2026-11-11, 2844 players, 26 events)

19 archetypes covering 69% of the online entries (of 107; shares renormalised over the included ones); builder elites 25.0% of the weight (cap 25%).

| archetype | online share | field weight | lists |
|---|---|---|---|
| Mega_Rayquaza | 12.3% | 13.3% | Mega_Rayquaza (online-6a87237/01); Mega_Rayquaza (online-6aea6ad/00); Mega_Rayquaza (online-6aea3ff/00) |
| elite: Hydrapple ex / Meganium | 0.0% | 9.4% | Hydrapple ex / Meganium; Hydrapple ex / Meganium |
| Dragapult | 7.9% | 8.6% | Dragapult (578/01); Dragapult (581/01); Dragapult (online-6aea6ad/00) |
| elite: Talonflame ex / Mega Kangaskhan ex | 0.0% | 8.3% | Talonflame ex / Mega Kangaskhan ex; Talonflame ex / Mega Kangaskhan ex |
| Basic_Box | 6.3% | 6.8% | Basic_Box (582/01); Basic_Box (online-6aea285/00); Basic_Box (online-6ae901a/00) |
| Slowking | 5.0% | 5.4% | Slowking (584/01); Slowking (online-6ae901a/00); Slowking (online-6aea6ad/00) |
| elite: Crustle / Mega Kangaskhan ex | 0.0% | 5.2% | Crustle / Mega Kangaskhan ex |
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
| elite: Mega Lopunny ex / Mega Froslass ex | 0.0% | 2.1% | Mega Lopunny ex / Mega Froslass ex |
| Festival_Lead | 1.9% | 2.1% | Festival_Lead (online-6aea6ad/00); Festival_Lead (online-6aea3ff/00); Festival_Lead (579/03) |
| Dragapult_Blaziken | 1.8% | 2.0% | Dragapult_Blaziken (606/01); Dragapult_Blaziken (online-6aea285/00); Dragapult_Blaziken (online-6ae901a/00) |
| Greninja | 1.7% | 1.8% | Greninja (online-6aea285/00); Greninja (online-6ae901a/00); Greninja (online-6af06b6/00) |
| Rocket_s_Honchkrow | 1.7% | 1.8% | Rocket_s_Honchkrow (online-6aea285/00); Rocket_s_Honchkrow (online-6af06b6/00); Rocket_s_Honchkrow (584/02) |
| Sharpedo_Toxtricity | 1.6% | 1.7% | Sharpedo_Toxtricity (online-6aea285/00); Sharpedo_Toxtricity (online-6ae901a/00); Sharpedo_Toxtricity (581/03) |

## Best new decks (built from scratch, no tournament ancestor)

Scratch islands are protected (they never receive tournament-derived decks), so these are the builder's own ideas. 'off-meta' = none of the main Pokemon is the core of a meta archetype. Judged against the same real field; the top ones are also in the verification table (role 'new').

| # | deck | off-meta | win vs field | win vs meta only | conservative | best matchups | worst matchups |
|---|---|---|---|---|---|---|---|
| 38 | Sinistcha ex / Mega Manectric ex | yes | 2.7% ±0.6 | 3.0% ±0.7 | - | Slowking (584/01) 12%, Slowking (online-6 10%, Dhelmise (online-6 9% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 39 | Bouffalant ex / Meowth ex | yes | 2.7% ±0.6 | 3.1% ±0.7 | - | Dragapult (578/01) 11%, Dragapult_Blaziken 8%, Dragapult_Blaziken 8% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 40 | Aromatisse / Bouffalant ex | yes | 2.5% ±0.6 | 2.9% ±0.7 | - | Dragapult (online- 11%, Dragapult (581/01) 8%, Dragapult_Blaziken 8% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 41 | Fletchinder / Tornadus | yes | 2.1% ±0.6 | 2.4% ±0.6 | - | Dragapult (online- 9%, Talonflame_Dusknoi 9%, Festival_Lead (onl 6% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 42 | Meganium / Noivern ex | no | 2.1% ±0.6 | 2.4% ±0.6 | - | Dragapult (578/01) 6%, Dragapult (581/01) 6%, Dragapult_Dudunspa 6% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 43 | Lokix / Yanmega ex | yes | 1.8% ±0.5 | 1.9% ±0.5 | - | Festival_Lead (onl 5%, Dragapult (578/01) 3%, Dragapult (online- 3% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 44 | Cinccino / Larvesta | yes | 3.4% ±0.7 | 3.9% ±0.8 | - | Dragapult_Dudunspa 17%, Dragapult (578/01) 14%, Dragapult (581/01) 11% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 45 | Thievul / Alcremie | yes | 2.2% ±0.6 | 2.4% ±0.6 | - | Dragapult (578/01) 6%, Dragapult (581/01) 6%, Slowking (online-6 6% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |
| 46 | Sharpedo / Krookodile | no | 1.9% ±0.6 | 1.8% ±0.5 | - | N_s_Zoroark (onlin 6%, Festival_Lead (579 6%, Dhelmise (online-6 5% | Talonflame ex / Me 2%, Mega Lopunny ex /  2%, Crustle / Mega Kan 2% |

### New: Sinistcha ex / Mega Manectric ex (#38, 2.7% vs field)

```
# Pokemon (23)
1 Electrike [sv10-75]
3 Hoothoot [sv5-126]
3 Mega Manectric ex
1 N's Zorua
3 Noctowl [sv5-127]
1 Pikachu [me55-50]
4 Poltchageist [sv6-20]
4 Raichu [sv5-52]
3 Sinistcha ex
# Trainer (28)
4 Ange Floette
2 Antique Sail Fossil
3 Cynthia's Power Weight
3 Dark Bell
3 Fennel
4 Naveen
1 Night Stretcher
4 Punk Helmet
4 Redeemable Ticket
# Energy (9)
9 Basic Lightning Energy
```

### New: Bouffalant ex / Meowth ex (#39, 2.7% vs field)

```
# Pokemon (20)
3 Bouffalant ex
3 Meowth ex
1 Noibat [me2pt5-156]
3 Spritzee [sv8pt5-38]
1 Tangela [me1-6]
4 Tornadus [sv7-120]
3 Wattrel [sv6-75]
2 Zacian [me55-106]
# Trainer (27)
1 Acerola's Mischief
4 Celebratory Fanfare
3 Ciphermaniac's Codebreaking
3 Ethan's Adventure
4 Haban Berry
4 Iron Defender [me5-110]
4 Lucian
4 Powerglass
# Energy (13)
4 Basic Fire Energy
7 Basic Lightning Energy
1 Basic Metal Energy [sv6pt5-99]
1 Basic Psychic Energy [sv3pt5-207]
```

### New: Aromatisse / Bouffalant ex (#40, 2.5% vs field)

```
# Pokemon (19)
4 Aromatisse [me3-36]
3 Bouffalant ex
3 Meowth ex
3 Spritzee [sv8pt5-38]
4 Tornadus [sv7-120]
2 Zacian [me55-106]
# Trainer (25)
1 Acerola's Mischief
2 Carmine
3 Counter Gain [sv8-169]
3 Ethan's Adventure
2 Fennel
4 Haban Berry
3 Lucian
1 Naveen
2 Pokémon Catcher [me3-82]
3 Prism Tower
1 Sparkling Crystal
# Energy (16)
16 Basic Psychic Energy [sv3pt5-207]
```

## Ranking (final raw-net evaluation vs the verification field, fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | games | conservative | sanity |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 0 (human) | 68.2% | ±1.8 | 71.8% ±1.7 | 4032 |  |  |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 66.5% | ±1.8 | 70.1% ±1.7 | 4032 |  | thin line 1 Bayleef -> 2 Meganium |
| 3 | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 65.4% | ±1.6 | 70.0% ±1.4 | 5440 |  |  |
| 4 | Ogerpon_Meganium_Hydrapple (online-6aea285/00) | meta list | -1 (meta) | 64.5% | ±1.6 | 69.0% ±1.5 | 5440 |  |  |
| 5 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 63.9% | ±1.5 | 67.6% ±1.5 | 5440 |  |  |
| 6 | Hydrapple ex / Meganium | human | 0 (human) | 63.4% | ±1.9 | 67.8% ±1.8 | 4032 |  |  |
| 7 | Hydrapple ex / Meganium | human | 0 (human) | 62.4% | ±1.6 | 66.0% ±1.5 | 5440 |  |  |
| 8 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 61.5% | ±1.6 | 67.1% ±1.5 | 4032 |  |  |
| 9 | Talonflame ex / Mega Kangaskhan ex | human | 0 (human) | 60.3% | ±1.6 | 63.6% ±1.5 | 5440 |  |  |
| 10 | Mega_Rayquaza (online-6aea3ff/00) | human seed | 0 (human) | 60.3% | ±1.6 | 64.0% ±1.4 | 5440 |  |  |
| 11 | Mega_Rayquaza (online-6a87237/01) | meta list | -1 (meta) | 60.2% | ±1.5 | 64.5% ±1.4 | 5440 |  |  |
| 12 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 60.0% | ±1.3 | 65.8% ±1.1 | 5440 |  |  |
| 13 | Mega Froslass ex / Mega Lopunny ex | human | 4 (human) | 60.0% | ±1.9 | 64.4% ±1.8 | 4032 |  |  |
| 14 | Alakazam_Dudunsparce (online-6aea285/00) | meta list | -1 (meta) | 59.9% | ±1.5 | 62.9% ±1.4 | 5440 |  |  |
| 15 | Crustle (584/04) | human seed | 6 (human) | 59.9% | ±1.4 | 66.5% ±1.2 | 5440 |  |  |
| 16 | Mega Froslass ex / Mega Lopunny ex | human | 4 (human) | 59.8% | ±1.9 | 62.8% ±1.8 | 4032 |  |  |
| 17 | Mega Froslass ex / Dudunsparce | human | 4 (human) | 58.8% | ±1.9 | 62.5% ±1.8 | 4032 |  | thin line 1 Buneary -> 2 Mega Lopunny ex |
| 18 | Mega Kangaskhan ex / Talonflame ex | human | 0 (human) | 57.8% | ±1.9 | 61.6% ±1.8 | 4032 |  |  |
| 19 | Alakazam / Dudunsparce | human | 2 (human) | 57.7% | ±1.8 | 62.7% ±1.7 | 4032 |  |  |
| 20 | Mega Lopunny ex / Mega Froslass ex | human | 4 (human) | 55.8% | ±1.9 | 58.8% ±1.9 | 4032 |  |  |
| 21 | Dusknoir / Talonflame ex | human | 4 (human) | 55.4% | ±1.9 | 59.5% ±1.8 | 4032 |  |  |
| 22 | Mega Lopunny ex / Mega Froslass ex | human | 4 (human) | 53.8% | ±1.9 | 57.5% ±1.9 | 4032 |  |  |
| 23 | Talonflame_Dusknoir (online-6aea6ad/00) | human seed | 4 (human) | 53.7% | ±1.6 | 56.9% ±1.5 | 5440 |  |  |
| 24 | Alakazam_Dudunsparce (online-6aea6ad/00) | human seed | 2 (human) | 53.3% | ±1.5 | 58.9% ±1.4 | 5440 |  |  |
| 25 | Lopunny_Dudunsparce (online-6aea6ad/05) | human seed | 4 (human) | 53.1% | ±1.6 | 57.4% ±1.5 | 5440 |  |  |
| 26 | Talonflame ex / Ethan's Ho-Oh ex | human | 0 (human) | 52.7% | ±1.8 | 56.4% ±1.8 | 4032 |  |  |
| 27 | Dhelmise (online-6aea6ad/00) | human seed | 6 (human) | 49.4% | ±1.5 | 56.2% ±1.5 | 5440 |  |  |
| 28 | Talonflame_Dusknoir (online-6aea285/00) | meta list | -1 (meta) | 48.3% | ±1.6 | 51.8% ±1.6 | 5440 |  |  |
| 29 | Dhelmise (online-6aea285/00) | meta list | -1 (meta) | 47.9% | ±1.5 | 54.1% ±1.4 | 5440 |  |  |
| 30 | Dragapult_Dudunsparce (online-6a87237/04) | human seed | 2 (human) | 39.0% | ±1.5 | 43.1% ±1.5 | 5440 |  |  |
| 31 | N_s_Zoroark (online-6aea6ad/00) | human seed | 0 (human) | 38.9% | ±1.5 | 43.8% ±1.5 | 5440 |  |  |
| 32 | Dragapult (online-6aea6ad/00) | human seed | 2 (human) | 37.9% | ±1.5 | 41.7% ±1.5 | 5440 |  |  |
| 33 | Basic_Box (online-6ae901a/00) | human seed | 4 (human) | 33.2% | ±1.4 | 38.5% ±1.5 | 5440 |  |  |
| 34 | Basic_Box (582/01) | meta list | -1 (meta) | 32.9% | ±1.4 | 38.3% ±1.5 | 5440 |  |  |
| 35 | Dragapult (578/01) | meta list | -1 (meta) | 28.5% | ±1.4 | 31.7% ±1.4 | 5440 |  |  |
| 36 | Slowking (584/01) | meta list | -1 (meta) | 13.1% | ±0.9 | 16.0% ±1.1 | 5440 |  |  |
| 37 | Slowking (online-6aea6ad/00) | human seed | 6 (human) | 9.8% | ±0.9 | 12.0% ±1.0 | 5440 |  |  |
| 38 | Sinistcha ex / Mega Manectric ex | scratch | 7 (scratch) | 2.7% | ±0.6 | 3.0% ±0.7 | 4032 |  | thin line 1 Electrike -> 3 Mega Manectric ex; thin line 1 Pikachu -> 4 Raichu |
| 39 | Bouffalant ex / Meowth ex | scratch | 3 (scratch) | 2.7% | ±0.6 | 3.1% ±0.7 | 4032 |  |  |
| 40 | Aromatisse / Bouffalant ex | scratch | 3 (scratch) | 2.5% | ±0.6 | 2.9% ±0.7 | 4032 |  |  |
| 41 | Fletchinder / Tornadus | scratch | 7 (scratch) | 2.1% | ±0.6 | 2.4% ±0.6 | 4032 |  |  |
| 42 | Meganium / Noivern ex | scratch | 3 (scratch) | 2.1% | ±0.6 | 2.4% ±0.6 | 4032 |  | thin line 1 Bayleef -> 3 Meganium |
| 43 | Lokix / Yanmega ex | scratch | 7 (scratch) | 1.8% | ±0.5 | 1.9% ±0.5 | 4032 |  |  |
| 44 | Cinccino / Larvesta | scratch | 1 (scratch) | 3.4% | ±0.7 | 3.9% ±0.8 | 4032 |  | DEAD 1x Lombre (no Lotad in the list, no ability that puts it into play) |
| 45 | Thievul / Alcremie | scratch | 5 (scratch) | 2.2% | ±0.6 | 2.4% ±0.6 | 4032 |  | DEAD 1x Ethan's Quilava (no Ethan's Cyndaquil in the list, no ability that puts it into play) |
| 46 | Sharpedo / Krookodile | scratch | 7 (scratch) | 1.9% | ±0.6 | 1.8% ±0.5 | 4032 |  | DEAD 1x Krookodile (no Krokorok in the list and no Rare Candy line, no ability that puts it into play); thin line 1 Carvanha -> 3 Sharpedo |

## List sanity: 7 of 46 ranked decks flagged

Dead = an evolution card with no way into play in the list (no pre-evolution, no Rare Candy line, no ability such as Excited Dive); soft penalty, not a ban. Thin = one pre-evolution for >= 2 evolutions (or fewer than half). Basic Energy is canonicalised to one id per type.

- Hydrapple ex / Meganium (#2): thin line 1 Bayleef -> 2 Meganium
- Mega Froslass ex / Dudunsparce (#17): thin line 1 Buneary -> 2 Mega Lopunny ex
- Sinistcha ex / Mega Manectric ex (#38): thin line 1 Electrike -> 3 Mega Manectric ex; thin line 1 Pikachu -> 4 Raichu
- Meganium / Noivern ex (#42): thin line 1 Bayleef -> 3 Meganium
- Cinccino / Larvesta (#44): DEAD 1x Lombre (no Lotad in the list, no ability that puts it into play)
- Thievul / Alcremie (#45): DEAD 1x Ethan's Quilava (no Ethan's Cyndaquil in the list, no ability that puts it into play)
- Sharpedo / Krookodile (#46): DEAD 1x Krookodile (no Krokorok in the list and no Rare Candy line, no ability that puts it into play); thin line 1 Carvanha -> 3 Sharpedo

Built decks by origin: {'human': 17, 'scratch': 9}

### 1. Hydrapple ex / Meganium  (human, island 0)

final win 68.2% ±1.8; {'type_name': 'Grass', 'energy': 15, 'pokemon': 21, 'trainers': 24, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 73%, Mega_Rayquaza (online-6a 71%, Mega_Rayquaza (online-6a 70%, Dragapult (578/01) 85%, Dragapult (581/01) 86%, Dragapult (online-6aea6a 77%, Basic_Box (582/01) 94%, Basic_Box (online-6aea28 89%, Basic_Box (online-6ae901 83%, Slowking (584/01) 97%, Slowking (online-6ae901a 95%, Slowking (online-6aea6ad 97%, Ogerpon_Meganium_Hydrapp 48%, Ogerpon_Meganium_Hydrapp 48%, Ogerpon_Meganium_Hydrapp 50%, Alakazam_Dudunsparce (on 29%, Alakazam_Dudunsparce (on 44%, Alakazam_Dudunsparce (on 42%, Talonflame_Dusknoir (onl 55%, Talonflame_Dusknoir (onl 65%, Talonflame_Dusknoir (onl 58%, Dhelmise (online-6aea285 76%, Dhelmise (online-6ae901a 89%, Dhelmise (online-6aea6ad 85%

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
2 Boss's Orders
4 Bug Catching Set
4 Forest of Vitality
1 Judge
2 Lana's Aid
4 Lillie's Determination
1 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (15)
15 Basic Grass Energy
```

### 2. Hydrapple ex / Meganium  (human, island 0)

final win 66.5% ±1.8; {'type_name': 'Grass', 'energy': 17, 'pokemon': 19, 'trainers': 24, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01); sanity: thin line 1 Bayleef -> 2 Meganium

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Applin [sv6-17], 1 Tapu Bulu, 1 Fezandipiti ex

per opponent: Mega_Rayquaza (online-6a 74%, Mega_Rayquaza (online-6a 73%, Mega_Rayquaza (online-6a 79%, Dragapult (578/01) 80%, Dragapult (581/01) 76%, Dragapult (online-6aea6a 76%, Basic_Box (582/01) 91%, Basic_Box (online-6aea28 85%, Basic_Box (online-6ae901 74%, Slowking (584/01) 98%, Slowking (online-6ae901a 88%, Slowking (online-6aea6ad 95%, Ogerpon_Meganium_Hydrapp 61%, Ogerpon_Meganium_Hydrapp 42%, Ogerpon_Meganium_Hydrapp 55%, Alakazam_Dudunsparce (on 36%, Alakazam_Dudunsparce (on 53%, Alakazam_Dudunsparce (on 48%, Talonflame_Dusknoir (onl 56%, Talonflame_Dusknoir (onl 63%, Talonflame_Dusknoir (onl 55%, Dhelmise (online-6aea285 64%, Dhelmise (online-6ae901a 91%, Dhelmise (online-6aea6ad 91%

```
# Pokemon (19)
2 Applin [sv6-17]
1 Bayleef [me1-9]
1 Celebi [me1-12]
1 Chikorita [me2pt5-8]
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
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (17)
17 Basic Grass Energy
```

### 3. Talonflame ex / Mega Kangaskhan ex  (human, island 0)

final win 63.9% ±1.5; {'type_name': 'Colorless', 'energy': 17, 'pokemon': 14, 'trainers': 29, 'rule_box': 14, 'stage2': 2}; human ancestors: Mega_Rayquaza (online-6aea3ff/00)

key cards: 4 Mega Kangaskhan ex [me1-104], 2 Talonflame ex, 2 Meowth ex, 2 Mega Rayquaza ex, 2 Latias ex, 2 Ethan's Ho-Oh ex, 4 Ultra Ball, 4 Legendary Pyroduct

per opponent: Mega_Rayquaza (online-6a 55%, Mega_Rayquaza (online-6a 53%, Mega_Rayquaza (online-6a 54%, Dragapult (578/01) 84%, Dragapult (581/01) 91%, Dragapult (online-6aea6a 62%, Basic_Box (582/01) 73%, Basic_Box (online-6aea28 70%, Basic_Box (online-6ae901 85%, Slowking (584/01) 96%, Slowking (online-6ae901a 97%, Slowking (online-6aea6ad 97%, Ogerpon_Meganium_Hydrapp 35%, Ogerpon_Meganium_Hydrapp 55%, Ogerpon_Meganium_Hydrapp 32%, Alakazam_Dudunsparce (on 70%, Alakazam_Dudunsparce (on 76%, Alakazam_Dudunsparce (on 73%, Talonflame_Dusknoir (onl 61%, Talonflame_Dusknoir (onl 74%, Talonflame_Dusknoir (onl 53%, Dhelmise (online-6aea285 88%, Dhelmise (online-6ae901a 97%, Dhelmise (online-6aea6ad 70%

```
# Pokemon (14)
2 Ethan's Ho-Oh ex
2 Latias ex
4 Mega Kangaskhan ex [me1-104]
2 Mega Rayquaza ex
2 Meowth ex
2 Talonflame ex
# Trainer (29)
2 Adventure Lantern
2 Boss's Orders
2 Crispin
4 Cyrano
4 Energy Switch [me1-115]
1 Hero's Cape
2 Judge
4 Legendary Pyroduct
3 Lillie's Determination
1 Switch
4 Ultra Ball
# Energy (17)
12 Basic Fire Energy
5 Basic Lightning Energy
```

### 4. Hydrapple ex / Meganium  (human, island 0)

final win 63.4% ±1.9; {'type_name': 'Grass', 'energy': 14, 'pokemon': 20, 'trainers': 26, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 65%, Mega_Rayquaza (online-6a 71%, Mega_Rayquaza (online-6a 65%, Dragapult (578/01) 76%, Dragapult (581/01) 73%, Dragapult (online-6aea6a 79%, Basic_Box (582/01) 79%, Basic_Box (online-6aea28 79%, Basic_Box (online-6ae901 79%, Slowking (584/01) 95%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 97%, Ogerpon_Meganium_Hydrapp 62%, Ogerpon_Meganium_Hydrapp 50%, Ogerpon_Meganium_Hydrapp 56%, Alakazam_Dudunsparce (on 36%, Alakazam_Dudunsparce (on 45%, Alakazam_Dudunsparce (on 33%, Talonflame_Dusknoir (onl 52%, Talonflame_Dusknoir (onl 67%, Talonflame_Dusknoir (onl 50%, Dhelmise (online-6aea285 68%, Dhelmise (online-6ae901a 79%, Dhelmise (online-6aea6ad 76%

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
3 Boss's Orders
2 Briar
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (14)
14 Basic Grass Energy
```

### 5. Hydrapple ex / Meganium  (human, island 0)

final win 62.4% ±1.6; {'type_name': 'Grass', 'energy': 14, 'pokemon': 21, 'trainers': 25, 'rule_box': 9, 'stage2': 4}; human ancestors: Ogerpon_Meganium_Hydrapple (online-6ae901a/01)

key cards: 4 Teal Mask Ogerpon ex, 2 Meowth ex, 2 Meganium [me1-10], 2 Hydrapple ex, 2 Dipplin [sv8pt5-10], 2 Chikorita [me2pt5-8], 2 Bayleef [me1-9], 2 Applin [sv6-17]

per opponent: Mega_Rayquaza (online-6a 61%, Mega_Rayquaza (online-6a 67%, Mega_Rayquaza (online-6a 66%, Dragapult (578/01) 74%, Dragapult (581/01) 71%, Dragapult (online-6aea6a 68%, Basic_Box (582/01) 88%, Basic_Box (online-6aea28 82%, Basic_Box (online-6ae901 82%, Slowking (584/01) 95%, Slowking (online-6ae901a 95%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 49%, Ogerpon_Meganium_Hydrapp 42%, Ogerpon_Meganium_Hydrapp 45%, Alakazam_Dudunsparce (on 33%, Alakazam_Dudunsparce (on 41%, Alakazam_Dudunsparce (on 38%, Talonflame_Dusknoir (onl 61%, Talonflame_Dusknoir (onl 52%, Talonflame_Dusknoir (onl 60%, Dhelmise (online-6aea285 62%, Dhelmise (online-6ae901a 83%, Dhelmise (online-6aea6ad 78%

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
2 Boss's Orders
2 Briar
4 Bug Catching Set
4 Forest of Vitality
1 Judge
1 Lana's Aid
4 Lillie's Determination
1 Poké Pad
1 Team Rocket's Petrel
4 Ultra Ball
1 Unfair Stamp
# Energy (14)
14 Basic Grass Energy
```

### 6. Crustle / Mega Kangaskhan ex  (human, island 6)

final win 61.5% ±1.6; {'type_name': 'Grass', 'energy': 15, 'pokemon': 10, 'trainers': 35, 'rule_box': 4, 'stage2': 0}; human ancestors: Crustle (584/04)

key cards: 4 Mega Kangaskhan ex [me1-104], 3 Dwebble [sv10-11], 3 Crustle [sv10-12], 4 Team Rocket's Petrel, 4 Jumbo Ice Cream [me2-91], 4 Boss's Orders, 4 Growing Grass Energy [me3-86], 3 Pokégear 3.0

per opponent: Mega_Rayquaza (online-6a 24%, Mega_Rayquaza (online-6a 23%, Mega_Rayquaza (online-6a 27%, Dragapult (578/01) 98%, Dragapult (581/01) 95%, Dragapult (online-6aea6a 98%, Basic_Box (582/01) 86%, Basic_Box (online-6aea28 97%, Basic_Box (online-6ae901 88%, Slowking (584/01) 98%, Slowking (online-6ae901a 98%, Slowking (online-6aea6ad 98%, Ogerpon_Meganium_Hydrapp 70%, Ogerpon_Meganium_Hydrapp 77%, Ogerpon_Meganium_Hydrapp 67%, Alakazam_Dudunsparce (on 47%, Alakazam_Dudunsparce (on 85%, Alakazam_Dudunsparce (on 89%, Talonflame_Dusknoir (onl 74%, Talonflame_Dusknoir (onl 70%, Talonflame_Dusknoir (onl 74%, Dhelmise (online-6aea285 51%, Dhelmise (online-6ae901a 67%, Dhelmise (online-6aea6ad 65%

```
# Pokemon (10)
3 Crustle [sv10-12]
3 Dwebble [sv10-11]
4 Mega Kangaskhan ex [me1-104]
# Trainer (35)
4 Boss's Orders
3 Buddy-Buddy Poffin
3 Crispin
1 Handheld Fan
1 Hero's Cape
2 Hilda
4 Jumbo Ice Cream [me2-91]
3 Lillie's Determination
1 Lumiose City
3 Pokégear 3.0
1 Pokémon Center Lady
1 Prism Tower
2 Switch
4 Team Rocket's Petrel
1 Ultra Ball
1 Xerosic's Machinations
# Energy (15)
1 Basic Fighting Energy
1 Basic Fire Energy
3 Basic Grass Energy
1 Basic Psychic Energy [sv3pt5-207]
4 Growing Grass Energy [me3-86]
3 Mist Energy
2 Spiky Energy
```
