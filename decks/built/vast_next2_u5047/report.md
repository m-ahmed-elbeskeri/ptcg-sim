# Deck builder co-training: vast_next2_u5047

- meta check verdict: **FAIL** (`decks/meta_check/vast_next2_u5047/report.md`)
- flagged archetypes (NOT excluded; in the field at their real share): Crustle, Slowking

> **Results may be biased.** The meta check of this checkpoint did not pass (FAIL): the net pilot misjudges some archetypes, so the builder may favour decks the net plays well (or cannot play against) rather than strong decks. Flagged (kept in the field at their real online share, not excluded): Crustle, Slowking. Trust only decks that beat their seed under every pilot below.


## Recommendation

**No built deck beat its seed under every pilot**: the builder's changes are not shown to help. Best real list in the verification: Ogerpon_Meganium_Hydrapple (online-6ae901a/01) (63.3% conservative).

## Rounds

| build | pilot update | gens | games | decks | search min | best built deck | win vs field |
|---|---|---|---|---|---|---|---|
| vast_next2_u5047_r0 | 5047 | 10 | 1,054,760 | 2157 | 41 | Talonflame ex / Mega Kangaskhan ex | 64.2% ±1.4 |
| vast_next2_u5047_final | 5382 | 35 | 3,068,640 | 6957 | 149 | Hydrapple ex / Meganium | 71.8% ±2.5 |

## Verification of vast_next2_u5047_final: built minus seed per pilot (paired)

Verification pilots: P0 u5382 (vast_next2/latest.pt), P1 u3754 (vast_next/latest.pt); raw net 2048 games + `search:CKPT,mode=is,sims=128,leaves=8,batch=2048` (seats cand, target 512) per deck and pilot; 50 min.

| built deck | seed | P0 net | P0 search | P1 net | P1 search | verdict |
|---|---|---|---|---|---|---|
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +3.2 [+0.7, +5.8] | +1.2 [-3.6, +6.1] n=512 | +1.7 [-0.9, +4.3] | -0.9 [-6.1, +4.3] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +3.4 [+0.8, +6.0] | +6.2 [+1.5, +10.9] n=512 | +2.1 [-0.7, +4.9] | +0.8 [-4.3, +5.9] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +0.6 [-1.9, +3.1] | +3.2 [-1.7, +8.1] n=512 | -0.6 [-3.0, +1.8] | +0.1 [-4.5, +4.8] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.5 [-1.1, +4.0] | +0.9 [-4.6, +6.3] n=512 | -4.1 [-6.8, -1.4] | +0.7 [-4.2, +5.6] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.9 [-0.6, +4.5] | +6.3 [+1.7, +10.8] n=512 | -0.1 [-2.8, +2.5] | +4.2 [-0.2, +8.7] n=512 | **not shown** |
| Hydrapple ex / Meganium | Ogerpon_Meganium_Hydrapple (onli | +1.2 [-1.3, +3.8] | +3.6 [-1.1, +8.3] n=512 | +0.2 [-2.5, +2.8] | +2.6 [-2.1, +7.3] n=512 | **not shown** |

| # | deck | role | conservative | P0 search (n) | P1 search (n) | flags |
|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | built | 65.4% | 79.5% ±3.2 (n=512) | 71.5% ±3.8 (n=512) |  |
| 2 | Hydrapple ex / Meganium | built | 65.1% | 74.5% ±3.7 (n=512) | 69.8% ±3.8 (n=512) |  |
| 3 | Hydrapple ex / Meganium | built | 63.4% | 76.9% ±3.3 (n=512) | 73.3% ±3.8 (n=512) |  |
| 4 | Ogerpon_Meganium_Hydrapple (online-6ae901a/0 | seed | 63.3% | 73.3% ±3.6 (n=512) | 70.7% ±3.5 (n=512) |  |
| 5 | Hydrapple ex / Meganium | built | 63.1% | 79.5% ±3.3 (n=512) | 74.9% ±3.5 (n=512) |  |
| 6 | Hydrapple ex / Meganium | built | 62.9% | 76.4% ±2.9 (n=512) | 70.9% ±3.3 (n=512) |  |
| 7 | Ogerpon_Meganium_Hydrapple (online-6aea285/0 | meta | 61.5% | 75.7% ±3.4 (n=512) | 68.6% ±3.9 (n=512) |  |
| 8 | Hydrapple ex / Meganium | built | 59.2% | 74.1% ±3.8 (n=512) | 71.5% ±3.7 (n=512) |  |
| 9 | Mega_Rayquaza (online-6a87237/01) | meta | 50.1% | 71.1% ±3.3 (n=512) | 65.8% ±3.6 (n=512) |  |
| 10 | Alakazam_Dudunsparce (online-6aea285/00) | meta | 47.6% | 62.1% ±3.9 (n=512) | 75.9% ±3.2 (n=512) |  |

Field: 19 real-meta archetypes (69% of online entries, online 2026-11-07..2026-11-11, 2844 players, 26 events), builder elites 25.0% (cap 25%).

## Top built decks (vast_next2_u5047_final, final raw-net evaluation on fresh seeds)

| # | deck | origin | island | win vs field | 95% CI | win vs meta only | search-verified |
|---|---|---|---|---|---|---|---|
| 1 | Hydrapple ex / Meganium | human | 0 (human) | 71.8% | ±2.5 | 73.5% ±1.9 | 74.5% ±3.7 (n=512) |
| 2 | Hydrapple ex / Meganium | human | 0 (human) | 71.7% | ±1.9 | 75.4% ±1.5 | 79.5% ±3.2 (n=512) |
| 3 | Hydrapple ex / Meganium | human | 2 (human) | 70.0% | ±1.3 | 75.9% ±1.6 | 76.4% ±2.9 (n=512) |
| 4 | Hydrapple ex / Meganium | human | 2 (human) | 69.0% | ±2.6 | 72.9% ±1.9 | 74.1% ±3.8 (n=512) |
| 5 | Hydrapple ex / Meganium | human | 0 (human) | 68.7% | ±2.6 | 73.9% ±1.9 | 79.5% ±3.3 (n=512) |
| 6 | Hydrapple ex / Meganium | human | 0 (human) | 68.5% | ±2.6 | 72.4% ±2.0 | 76.9% ±3.3 (n=512) |
| 7 | Hydrapple ex / Meganium | human | 0 (human) | 68.4% | ±2.6 | 73.7% ±1.9 |  |
| 8 | Mega Kangaskhan ex / Talonflame ex | human | 0 (human) | 67.5% | ±1.9 | 74.4% ±1.6 |  |
| 10 | Hydrapple ex / Meganium | human | 0 (human) | 66.8% | ±2.6 | 71.0% ±2.0 |  |
| 11 | Hydrapple ex / Meganium | human | 0 (human) | 66.7% | ±2.6 | 73.3% ±2.0 |  |
| (best human seed) | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 65.5% | ±1.9 | 73.1% ±1.6 | |

Deck lists and per-opponent numbers: `decks/built/vast_next2_u5047/vast_next2_u5047_final/report.md`.
