# Meta check: local_u3754_fixed

- checkpoint `py/python/train/runs/vast_next/latest.pt`, update 3754, pilot `net`
- 58,560 net games, 60 lists, 20 archetypes; seat 0 wins 50.1%, self-mirror seat 0 49.1%, draws 0.30%
- search run: none
- real side: 1368 published lists from 26 tournaments; JP archetypes without a comparable real metric (left out of the correlations): Mega_Kangaskhan_Ogerpon, Mega_Kangaskhan_Mega_Rayquaza, Ogerpon_Mega_Kangaskhan, Mega_Kangaskhan_Crustle

## Verdict

**FAIL** against the pass bar of `decks/meta_check/report.md` section 5.

| criterion | result | value |
|---|---|---|
| no archetype > 15 pp from its search-pilot strength | **FAIL** | not checked (no search run) |
| < 15% of archetype cells outside 25-75% | **FAIL** | 30.0% of 190 cells outside 25-75% |
| rho vs real match WR (Limitless online) >= 0.5 | **FAIL** | rho +0.37 [-0.09, +0.62] over 15 archetypes |
| no archetype > 15 pp from its real match WR | **FAIL** | max |bot - real| = 30.7 pp (Slowking) |

Flagged (likely misjudged by the net pilot; the deck builder leaves them out of its seeds and meta field when the check fails):

- Slowking: net strength 11% vs the field
- Crustle: bot 75% vs real match WR 52%
- Rocket_s_Honchkrow: misjudged in the previous check, not re-checked by search

## Strength vs the field (net pilot)

| # | archetype | win% meta-wtd | win% unwtd | rank 95% CI | search win% (gap) | share | top-8 share | conversion |
|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Kangaskhan_Crustle (JP) | 72.3 | 66.3 | 1-2 |  | - | - | - |
| 2 | Crustle | 72.3 | 67.6 | 1-2 |  | 3.2% | 4.8% | 1.50 |
| 3 | Mega_Kangaskhan_Mega_Rayquaza (JP) | 69.1 | 72.7 | 3-3 |  | - | - | - |
| 4 | Hydrapple | 59.4 | 61.5 | 4-4 |  | 3.7% | 2.4% | 0.66 |
| 5 | Dragapult | 55.4 | 57.0 | 5-6 |  | 24.7% | 24.2% | 0.98 |
| 6 | Dragapult_Dudunsparce | 53.2 | 55.8 | 5-9 |  | 4.5% | 4.3% | 0.96 |
| 7 | Dragapult_Blaziken | 52.9 | 56.8 | 6-9 |  | 4.7% | 6.8% | 1.45 |
| 8 | Mega_Kangaskhan_Ogerpon (JP) | 52.2 | 55.1 | 6-9 |  | - | - | - |
| 9 | Alakazam_Dudunsparce | 51.9 | 49.4 | 6-9 |  | 4.8% | 4.3% | 0.90 |
| 10 | Dragapult_Dusknoir | 48.5 | 52.0 | 10-12 |  | 7.5% | 8.7% | 1.17 |
| 11 | Dhelmise | 48.1 | 47.7 | 10-12 |  | 1.5% | 1.9% | 1.32 |
| 12 | Ogerpon_Mega_Kangaskhan (JP) | 46.6 | 50.2 | 10-12 |  | - | - | - |
| 13 | Basic_Box | 43.0 | 42.9 | 13-14 |  | 6.8% | 5.3% | 0.78 |
| 14 | Festival_Lead | 42.1 | 47.9 | 13-15 |  | 3.9% | 1.0% | 0.24 |
| 15 | Raging_Bolt_Ogerpon | 40.4 | 40.9 | 14-17 |  | 4.1% | 4.8% | 1.18 |
| 16 | Alakazam_Dusknoir | 39.6 | 38.4 | 15-17 |  | 1.4% | 1.4% | 1.04 |
| 17 | Rocket_s_Honchkrow | 38.4 | 45.1 | 15-18 |  | 1.8% | 1.9% | 1.10 |
| 18 | N_s_Zoroark | 36.9 | 39.9 | 17-19 |  | 6.4% | 1.4% | 0.23 |
| 19 | Rocket_s_Mewtwo | 35.6 | 41.1 | 18-19 |  | 1.8% | 1.9% | 1.10 |
| 20 | Slowking | 10.7 | 11.8 | 20-20 |  | 4.4% | 6.3% | 1.43 |

## Bot strength vs real match win rate (Limitless online 2026-11-07..2026-11-11, 2844 players)

Bot strength here is weighted by the real online entry shares. The real WR includes mirrors, so popular decks are pulled toward 50%.

| archetype | bot win% (online-wtd) | real match WR | 95% | gap | entry share |
|---|---|---|---|---|---|
| Rocket_s_Honchkrow | 46.0 | 53.7 | ±6.1 | -7.7 | 1.7% |
| Dragapult_Dudunsparce | 57.2 | 53.0 | ±4.6 | +4.2 | 2.8% |
| Alakazam_Dusknoir | 45.5 | 52.9 | ±7.8 | -7.4 | 1.2% |
| Dragapult_Blaziken | 58.7 | 51.9 | ±6.0 | +6.8 | 1.8% |
| Crustle | 75.2 | 51.8 | ±5.2 | +23.3 | 2.4% |
| N_s_Zoroark | 44.6 | 51.4 | ±4.9 | -6.8 | 2.8% |
| Dragapult | 58.8 | 50.6 | ±2.9 | +8.3 | 7.9% |
| Festival_Lead | 48.9 | 50.5 | ±5.9 | -1.6 | 1.9% |
| Basic_Box | 47.6 | 50.2 | ±3.3 | -2.6 | 6.3% |
| Alakazam_Dudunsparce | 55.9 | 49.5 | ±4.1 | +6.4 | 3.8% |
| Dhelmise | 53.3 | 47.2 | ±4.8 | +6.0 | 3.0% |
| Dragapult_Dusknoir | 52.6 | 46.0 | ±7.4 | +6.6 | 1.2% |
| Slowking | 14.3 | 45.0 | ±3.8 | -30.7 | 5.0% |
| Rocket_s_Mewtwo | 44.0 | 44.6 | ±10.7 | -0.6 | 0.5% |
| Raging_Bolt_Ogerpon | 45.6 | 44.2 | ±10.0 | +1.4 | 0.7% |

Top-8 criterion (informational now): FAIL rho +0.41 [+0.13, +0.61]

## Rank agreement (Spearman, meta-weighted net strength vs real metric, 95% bootstrap CI)

| metric | rho | 95% CI | reliability (full) |
|---|---|---|---|
| conversion | +0.04 | [-0.24, +0.48] | +0.09 |
| conversion16 | -0.24 | [-0.45, +0.23] | -0.02 |
| pct | +0.42 | [-0.12, +0.67] | -0.23 |
| share | +0.24 | [+0.08, +0.40] | +0.87 |
| top8_share | +0.41 | [+0.13, +0.61] | +0.75 |

Matchup matrix: `matchups_net.csv`; all numbers: `analysis.json`, `verdict.json`.

META_CHECK FAIL: FAIL not checked (no search run); FAIL 30.0% of 190 cells outside 25-75%; FAIL rho +0.37 [-0.09, +0.62] over 15 archetypes; FAIL max |bot - real| = 30.7 pp (Slowking); spearman(top8_share) +0.41
