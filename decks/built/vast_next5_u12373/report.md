# Deck builder co-training: vast_next5_u12373

- meta check verdict: **SKIPPED** (`decks/meta_check/vast_next5_u12373/report.md`)
- flagged archetypes (NOT excluded; in the field at their real share): none

> Meta check skipped (META_CHECK=0).

## Recommendation

**Play the built deck Alakazam / Dudunsparce**: it beat its seed (Alakazam_Dudunsparce (online-6aea6ad/00)) under every verification pilot (1 built deck(s) did).

## Rounds

| build | pilot update | gens | games | decks | search min | best built deck | win vs field |
|---|---|---|---|---|---|---|---|
| vast_next5_u12373_r0 | 12373 | 12 | 1,231,488 | 2541 | 48 | Hydrapple ex / Meganium | 68.2% ±1.8 |
| vast_next5_u12373_final | 12500 | 54 | 4,568,940 | 10605 | 181 | Hydrapple ex / Meganium | 70.3% ±2.5 |

## Verification of vast_next5_u12373_final: built minus seed per pilot (paired)

Verification pilots: P0 u12500 (vast_next5/latest.pt), P1 u5969 (vast_next3/u5969.pt); raw net 2048 games + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats cand, target 512) per deck and pilot; 44 min.

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +2.2 [-0.4, +4.9] | +2.3 [-2.7, +7.3] n=512 | +5.3 [+2.6, +8.1] | +5.5 [+0.1, +10.8] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | -0.7 [-3.2, +1.9] | +1.5 [-3.4, +6.4] n=512 | +2.0 [-0.6, +4.6] | +0.5 [-4.5, +5.4] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | -1.1 [-3.8, +1.5] | -1.5 [-6.9, +3.9] n=512 | +0.5 [-2.2, +3.1] | -1.7 [-7.4, +3.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | -1.5 [-4.1, +1.2] | -1.7 [-6.9, +3.6] n=512 | +1.7 [-1.0, +4.3] | +1.3 [-3.9, +6.5] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | -4.1 [-6.8, -1.4] | +1.0 [-4.2, +6.3] n=512 | -2.8 [-5.6, -0.0] | -0.6 [-6.1, +4.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | -4.7 [-7.4, -2.0] | -6.4 [-11.8, -1.0] n=512 | -3.1 [-5.9, -0.4] | -4.5 [-9.9, +1.0] n=512 | **WORSE than seed** |
| Mega Lopunny ex / Dudunsparce | Lopunny_Dudunsparce (online-6aea | +2.6 [+0.0, +5.3] | +5.0 [+0.1, +9.9] n=512 | -3.3 [-6.1, -0.5] | +2.1 [-3.3, +7.6] n=512 | **not shown** |
| Alakazam / Dudunsparce | Alakazam_Dudunsparce (online-6ae | +4.5 [+2.0, +6.9] | +5.5 [+0.6, +10.5] n=512 | +6.3 [+3.7, +8.8] | +8.1 [+3.3, +13.0] n=512 | **IMPROVEMENT (all pilots)** |

| # | deck | role | conservative | P0 search (n) | P1 search (n) | flags |
|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | built | 66.3% | 71.6% ±3.7 (n=512) | 76.7% ±3.5 (n=512) |  |
| 2 | Hydrapple ex / Meganium | built | 63.3% | 70.8% ±3.4 (n=512) | 71.7% ±3.1 (n=512) |  |
| 3 | Hydrapple ex / Meganium | built | 62.7% | 67.7% ±3.7 (n=512) | 72.6% ±3.8 (n=512) |  |
| 4 | Hydrapple ex / Meganium | built | 61.6% | 67.9% ±3.9 (n=512) | 69.5% ±3.7 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 5 | Ogerpon_Meganium_Hydrapple (online-6ae901a/0 | seed | 61.1% | 69.3% ±3.8 (n=512) | 71.3% ±3.8 (n=512) |  |
| 6 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 61.0% | 65.6% ±3.9 (n=512) | 70.5% ±4.0 (n=512) |  |
| 7 | Hydrapple ex / Meganium | built | 58.2% | 70.4% ±3.8 (n=512) | 70.7% ±4.0 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 8 | Hydrapple ex / Meganium | built | 58.0% | 63.0% ±4.0 (n=512) | 66.8% ±4.0 (n=512) | thin line 1 Applin -> 2 Dipplin |
| 9 | Alakazam / Dudunsparce | built | 57.3% | 64.0% ±3.7 (n=512) | 67.3% ±3.8 (n=512) |  |
| 10 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 56.9% | 65.9% ±3.5 (n=512) | 66.0% ±3.8 (n=512) |  |
| 11 | Mega_Rayquaza (online-6a87237/01) | meta | 52.6% | 65.8% ±3.6 (n=512) | 66.9% ±3.7 (n=512) |  |
| 12 | Alakazam_Dudunsparce (online-6aea6ad/00) | seed | 51.0% | 58.5% ±3.7 (n=512) | 59.2% ±3.7 (n=512) |  |
| 13 | Lopunny_Dudunsparce (online-6aea6ad/05) | seed | 50.2% | 65.4% ±3.7 (n=512) | 59.1% ±3.9 (n=512) |  |
| 14 | Mega Lopunny ex / Dudunsparce | built | 46.9% | 70.4% ±3.9 (n=512) | 61.2% ±3.9 (n=512) |  |
| 15 | Erika's Vileplume ex / Shuckle | new | 0.8% | 4.5% ±1.8 (n=512) | 2.4% ±1.6 (n=512) |  |
| 16 | Kilowattrel / Snorlax | new | 0.7% | 3.3% ±1.7 (n=512) | 2.2% ±1.4 (n=512) |  |
| 17 | Wailord | new | 0.6% | 2.6% ±1.5 (n=512) | 2.1% ±1.5 (n=512) |  |

Field: 19 real-meta archetypes (69% of online entries, online 2026-11-07..2026-11-11, 2844 players, 26 events), builder elites 25.0% (cap 25%).

## Top built decks (vast_next5_u12373_final, final raw-net evaluation on fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | search-verified |
|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 0 (human) | 70.3% | ±2.5 | 72.0% ±1.9 | 71.6% ±3.7 (n=512) |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 66.8% | ±1.4 | 69.5% ±1.7 | 70.8% ±3.4 (n=512) |
| 3 | Hydrapple ex / Meganium | human | 0 (human) | 65.9% | ±2.6 | 68.6% ±2.0 | 67.9% ±3.9 (n=512) |
| 5 | Hydrapple ex / Meganium | human | 0 (human) | 63.9% | ±2.6 | 68.2% ±2.0 | 67.7% ±3.7 (n=512) |
| 6 | Hydrapple ex / Meganium | human | 0 (human) | 63.4% | ±2.6 | 67.2% ±2.0 | 70.4% ±3.8 (n=512) |
| 8 | Hydrapple ex / Meganium | human | 0 (human) | 61.9% | ±2.6 | 66.6% ±2.0 | 63.0% ±4.0 (n=512) |
| 10 | Mega Lopunny ex / Dudunsparce | human | 4 (human) | 59.5% | ±2.6 | 63.5% ±2.1 | 70.4% ±3.9 (n=512) |
| 12 | Alakazam / Dudunsparce | human | 2 (human) | 58.8% | ±2.6 | 62.1% ±1.9 | 64.0% ±3.7 (n=512) |
| 13 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 58.7% | ±2.4 | 62.5% ±1.6 |  |
| 14 | Dudunsparce / Mega Lopunny ex | human | 4 (human) | 58.6% | ±2.6 | 64.1% ±2.1 |  |
| (best human seed) | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 62.6% | ±1.9 | 68.5% ±1.7 | |

Deck lists and per-opponent numbers: `decks/built/vast_next5_u12373/vast_next5_u12373_final/report.md`.
