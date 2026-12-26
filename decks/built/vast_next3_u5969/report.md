# Deck builder co-training: vast_next3_u5969

- meta check verdict: **FAIL** (`decks/meta_check/vast_next3_u5969/report.md`)
- flagged archetypes (NOT excluded; in the field at their real share): Crustle, Slowking

> **Results may be biased.** The meta check of this checkpoint did not pass (FAIL): the net pilot misjudges some archetypes, so the builder may favour decks the net plays well (or cannot play against) rather than strong decks. Flagged (kept in the field at their real online share, not excluded): Crustle, Slowking. Trust only decks that beat their seed under every pilot below.


## Recommendation

**No built deck beat its seed under every pilot**: the builder's changes are not shown to help. Best real list in the verification: Crustle (584/04) (63.4% conservative).

## Rounds

| build | pilot update | gens | games | decks | search min | best built deck | win vs field |
|---|---|---|---|---|---|---|---|
| vast_next3_u5969_r0 | 5969 | 10 | 1,041,748 | 2157 | 41 | Crustle / Mega Kangaskhan ex | 66.4% ±1.5 |
| vast_next3_u5969_final | 6000 | 35 | 3,083,072 | 6957 | 145 | Crustle / Mega Kangaskhan ex | 67.0% ±1.5 |

## Verification of vast_next3_u5969_final: built minus seed per pilot (paired)

Verification pilots: P0 u6000 (vast_next3/latest.pt), P1 u5382 (vast_next2/latest.pt); raw net 2048 games + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats cand, target 512) per deck and pilot; 30 min.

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

| # | deck | role | conservative | P0 search (n) | P1 search (n) | flags |
|---|---|---|---|---|---|---|
| 1 | Crustle (584/04) | seed | 63.4% | 70.0% ±3.2 (n=512) | 66.9% ±3.5 (n=512) |  |
| 2 | Crustle / Mega Kangaskhan ex | built | 62.5% | 69.2% ±3.0 (n=512) | 65.9% ±3.0 (n=512) |  |
| 3 | Crustle / Mega Kangaskhan ex | built | 62.2% | 71.3% ±3.6 (n=512) | 67.8% ±3.3 (n=512) |  |
| 4 | Crustle / Mega Kangaskhan ex | built | 62.0% | 71.0% ±3.2 (n=512) | 69.5% ±3.0 (n=512) |  |
| 5 | Crustle / Mega Kangaskhan ex | built | 61.5% | 66.0% ±3.5 (n=512) | 67.1% ±3.7 (n=512) |  |
| 6 | Crustle / Mega Kangaskhan ex | built | 61.4% | 71.0% ±3.8 (n=512) | 64.8% ±3.4 (n=512) |  |
| 7 | Crustle / Mega Kangaskhan ex | built | 60.7% | 68.4% ±3.3 (n=512) | 65.5% ±3.1 (n=512) |  |
| 8 | Crustle / Mega Kangaskhan ex | built | 59.5% | 66.8% ±3.4 (n=512) | 68.2% ±3.4 (n=512) | DEAD 1x Hydreigon ex (no Zweilous in the list and no Rare Candy line, no ability that puts it into play) |
| 9 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 56.1% | 61.3% ±4.1 (n=512) | 74.6% ±3.7 (n=512) |  |
| 10 | Crustle / Mega Kangaskhan ex | built | 53.2% | 67.3% ±3.7 (n=512) | 62.4% ±3.2 (n=512) |  |
| 11 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 49.2% | 63.4% ±3.8 (n=512) | 60.4% ±3.8 (n=512) |  |
| 12 | Dhelmise (online-6aea285/00) | meta | 48.1% | 62.1% ±4.1 (n=512) | 58.2% ±3.9 (n=512) |  |

Field: 19 real-meta archetypes (69% of online entries, online 2026-11-07..2026-11-11, 2844 players, 26 events), builder elites 25.0% (cap 25%).

## Top built decks (vast_next3_u5969_final, final raw-net evaluation on fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | search-verified |
|---|---|---|---|---|---|---|---|
| 1 | Crustle / Mega Kangaskhan ex | human | 2 (human) | 67.0% | ±1.5 | 70.1% ±1.5 | 71.0% ±3.2 (n=512) |
| 2 | Crustle / Mega Kangaskhan ex | human | 0 (human) | 65.8% | ±2.1 | 70.1% ±1.9 | 71.0% ±3.8 (n=512) |
| 4 | Crustle / Mega Kangaskhan ex | human | 1 (scratch) | 64.8% | ±2.2 | 68.9% ±1.9 | 71.3% ±3.6 (n=512) |
| 5 | Crustle / Mega Kangaskhan ex | human | 2 (human) | 64.6% | ±1.6 | 68.9% ±1.5 | 69.2% ±3.0 (n=512) |
| 6 | Crustle / Mega Kangaskhan ex | human | 1 (scratch) | 64.5% | ±2.2 | 68.7% ±1.9 | 66.0% ±3.5 (n=512) |
| 7 | Crustle / Mega Kangaskhan ex | human | 0 (human) | 65.6% | ±2.1 | 68.6% ±1.9 | 66.8% ±3.4 (n=512) |
| 8 | Crustle / Mega Kangaskhan ex | human | 6 (human) | 64.1% | ±2.1 | 68.5% ±1.9 | 68.4% ±3.3 (n=512) |
| 9 | Crustle / Mega Kangaskhan ex | human | 7 (scratch) | 63.6% | ±2.1 | 66.5% ±1.9 | 67.3% ±3.7 (n=512) |
| 10 | Crustle / Mega Kangaskhan ex | human | 7 (scratch) | 63.0% | ±2.1 | 66.6% ±1.9 |  |
| 11 | Hydrapple ex / Meganium | human | 0 (human) | 62.6% | ±1.7 | 70.0% ±1.6 |  |
| (best human seed) | Crustle (584/04) | human seed | 6 (human) | 65.6% | ±1.6 | 69.4% ±1.5 | |

Deck lists and per-opponent numbers: `decks/built/vast_next3_u5969/vast_next3_u5969_final/report.md`.
