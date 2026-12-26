# Deck builder co-training: vast_next4_u9161

- meta check verdict: **SKIPPED** (`decks/meta_check/vast_next4_u9161/report.md`)
- flagged archetypes (NOT excluded; in the field at their real share): none

> Meta check skipped (META_CHECK=0).

## Recommendation

**No built deck beat its seed under every pilot**: the builder's changes are not shown to help. Best real list in the verification: Crustle (584/04) (61.9% conservative).

## Rounds

| build | pilot update | gens | games | decks | search min | best built deck | win vs field |
|---|---|---|---|---|---|---|---|
| vast_next4_u9161_r0 | 9161 | 12 | 1,213,270 | 2541 | 46 | Hydrapple ex / Meganium | 65.7% ±1.6 |
| vast_next4_u9161_final | 9200 | 54 | 4,505,526 | 10605 | 181 | Crustle / Mega Kangaskhan ex | 63.9% ±2.1 |

## Verification of vast_next4_u9161_final: built minus seed per pilot (paired)

Verification pilots: P0 u9200 (vast_next4/latest.pt), P1 u3754 (vast_next/latest.pt); raw net 2048 games + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats cand, target 512) per deck and pilot; 40 min.

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -1.7 [-4.1, +0.8] | -2.5 [-7.2, +2.3] n=512 | -3.4 [-5.6, -1.2] | -0.0 [-4.5, +4.4] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.1 [-1.4, +3.7] | -0.5 [-6.1, +5.0] n=512 | +2.1 [-0.4, +4.5] | +2.9 [-2.1, +7.8] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | +0.7 [-1.6, +3.0] | -2.6 [-7.4, +2.1] n=512 | -1.3 [-3.4, +0.7] | -1.1 [-5.2, +3.1] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -1.9 [-4.3, +0.5] | +0.7 [-4.1, +5.5] n=512 | -2.7 [-4.9, -0.5] | +1.7 [-3.2, +6.6] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.3 [-1.2, +3.8] | -0.4 [-5.6, +4.9] n=512 | -0.9 [-3.4, +1.6] | -3.1 [-8.0, +1.8] n=512 | **not shown** |
| Crustle / Mega Kangaskhan ex | Crustle (584/04) | -0.5 [-2.9, +2.0] | +1.5 [-3.2, +6.2] n=512 | -1.3 [-3.6, +0.9] | +2.1 [-2.5, +6.7] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.6 [-1.0, +4.2] | +0.2 [-5.4, +5.7] n=512 | -2.2 [-4.7, +0.3] | -6.3 [-11.1, -1.5] n=512 | **WORSE than seed** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.2 [-1.4, +3.7] | -1.6 [-6.8, +3.7] n=512 | +1.0 [-1.5, +3.6] | -2.8 [-8.1, +2.4] n=512 | **not shown** |

| # | deck | role | conservative | P0 search (n) | P1 search (n) | flags |
|---|---|---|---|---|---|---|
| 1 | Crustle (584/04) | seed | 61.9% | 65.6% ±3.6 (n=512) | 68.9% ±3.2 (n=512) |  |
| 2 | Hydrapple ex / Meganium | built | 60.3% | 66.6% ±3.7 (n=512) | 71.0% ±3.2 (n=512) |  |
| 3 | Crustle / Mega Kangaskhan ex | built | 60.0% | 67.1% ±3.3 (n=512) | 71.0% ±3.1 (n=512) | DEAD 1x Electivire ex (no Electabuzz in the list, no ability that puts it into play) |
| 4 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 59.9% | 73.8% ±3.6 (n=512) | 75.0% ±3.1 (n=512) |  |
| 5 | Crustle / Mega Kangaskhan ex | built | 59.7% | 63.1% ±3.4 (n=512) | 68.9% ±3.3 (n=512) |  |
| 6 | Crustle / Mega Kangaskhan ex | built | 59.6% | 62.9% ±3.3 (n=512) | 67.8% ±3.0 (n=512) |  |
| 7 | Hydrapple ex / Meganium | built | 59.5% | 65.6% ±3.4 (n=512) | 65.3% ±3.3 (n=512) |  |
| 8 | Crustle / Mega Kangaskhan ex | built | 58.6% | 66.3% ±3.6 (n=512) | 70.6% ±3.4 (n=512) | DEAD 1x Azumarill (no Marill in the list, no ability that puts it into play) |
| 9 | Ogerpon_Meganium_Hydrapple (online-6ae901a/0 | seed | 58.5% | 67.1% ±4.0 (n=512) | 68.1% ±3.6 (n=512) |  |
| 10 | Hydrapple ex / Meganium | built | 57.7% | 66.8% ±3.5 (n=512) | 65.0% ±3.4 (n=512) | Energy 13 -> 17 vs seed |
| 11 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 56.6% | 65.3% ±3.8 (n=512) | 64.4% ±3.7 (n=512) |  |
| 12 | Hydrapple ex / Meganium | built | 56.2% | 67.3% ±4.1 (n=512) | 61.8% ±3.8 (n=512) |  |
| 13 | Mega_Rayquaza (online-6a87237/01) | meta | 52.8% | 65.9% ±3.8 (n=512) | 68.6% ±3.8 (n=512) |  |
| 14 | Raichu / Antique Sail Fossil | new | 35.1% | 42.7% ±1.6 (n=512) | 42.7% ±1.6 (n=512) | DEAD 4x Raichu (no Pikachu in the list, no ability that puts it into play) |
| 15 | Torterra ex / Mega Golisopod ex | new | 2.6% | 4.8% ±2.0 (n=512) | 5.3% ±2.0 (n=512) |  |
| 16 | Dudunsparce ex / Medicham | new | 1.3% | 3.3% ±2.0 (n=512) | 5.0% ±2.2 (n=512) |  |

Field: 19 real-meta archetypes (69% of online entries, online 2026-11-07..2026-11-11, 2844 players, 26 events), builder elites 25.0% (cap 25%).

## Top built decks (vast_next4_u9161_final, final raw-net evaluation on fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | search-verified |
|---|---|---|---|---|---|---|---|
| 1 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 63.9% | ±2.1 | 66.1% ±1.8 | 63.1% ±3.4 (n=512) |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 63.6% | ±2.1 | 70.2% ±1.9 | 66.6% ±3.7 (n=512) |
| 3 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 62.9% | ±1.4 | 65.9% ±1.5 | 62.9% ±3.3 (n=512) |
| 5 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 63.8% | ±2.2 | 67.2% ±1.9 | 66.3% ±3.6 (n=512) |
| 7 | Hydrapple ex / Meganium | human | 0 (human) | 61.9% | ±1.6 | 67.7% ±1.7 | 66.8% ±3.5 (n=512) |
| 8 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 63.2% | ±2.1 | 66.0% ±1.8 | 67.1% ±3.3 (n=512) |
| 9 | Hydrapple ex / Meganium | human | 0 (human) | 61.4% | ±2.1 | 68.1% ±2.0 | 67.3% ±4.1 (n=512) |
| 10 | Hydrapple ex / Meganium | human | 0 (human) | 61.3% | ±2.0 | 68.6% ±1.9 | 65.6% ±3.4 (n=512) |
| 12 | Hydrapple ex / Meganium | human | 0 (human) | 60.6% | ±2.2 | 66.4% ±2.0 |  |
| 14 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 61.2% | ±2.1 | 64.7% ±1.8 |  |
| (best human seed) | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 60.9% | ±1.7 | 67.0% ±1.7 | |

Deck lists and per-opponent numbers: `decks/built/vast_next4_u9161/vast_next4_u9161_final/report.md`.
