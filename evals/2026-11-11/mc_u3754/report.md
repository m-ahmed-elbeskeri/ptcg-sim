# Meta check: mc_u3754

- checkpoint `py/python/train/runs/vast_next/latest.pt`, update 3754, pilot `net`
- 43,920 net games, 60 lists, 20 archetypes; seat 0 wins 49.5%, self-mirror seat 0 48.1%, draws 0.30%
- search run: none
- real side: 1368 published lists from 26 tournaments; JP archetypes without a comparable real metric (left out of the correlations): Mega_Kangaskhan_Ogerpon, Mega_Kangaskhan_Mega_Rayquaza, Ogerpon_Mega_Kangaskhan, Mega_Kangaskhan_Crustle

## Verdict

**FAIL** against the pass bar of `decks/meta_check/report.md` section 5.

| criterion | result | value |
|---|---|---|
| no archetype > 15 pp from its search-pilot strength | **FAIL** | not checked (no search run) |
| < 15% of archetype cells outside 25-75% | **FAIL** | 31.6% of 190 cells outside 25-75% |
| rho vs real match WR (Limitless online) >= 0.5 | **FAIL** | rho +0.04 [-0.37, +0.51] over 13 archetypes |
| no archetype > 15 pp from its real match WR | **FAIL** | max |bot - real| = 31.1 pp (Slowking) |

Flagged (likely misjudged by the net pilot; the deck builder leaves them out of its seeds and meta field when the check fails):

- Slowking: net strength 11% vs the field
- Crustle: bot 73% vs real match WR 53%
- Rocket_s_Honchkrow: misjudged in the previous check, not re-checked by search

## Strength vs the field (net pilot)

| # | archetype | win% meta-wtd | win% unwtd | rank 95% CI | search win% (gap) | share | top-8 share | conversion |
|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Kangaskhan_Crustle (JP) | 72.7 | 66.7 | 1-2 |  | - | - | - |
| 2 | Crustle | 72.1 | 67.1 | 1-2 |  | 3.2% | 4.8% | 1.50 |
| 3 | Mega_Kangaskhan_Mega_Rayquaza (JP) | 68.4 | 73.2 | 3-3 |  | - | - | - |
| 4 | Hydrapple | 60.3 | 62.9 | 4-4 |  | 3.7% | 2.4% | 0.66 |
| 5 | Dragapult | 54.5 | 55.7 | 5-8 |  | 24.7% | 24.2% | 0.98 |
| 6 | Dragapult_Dudunsparce | 54.3 | 56.8 | 5-9 |  | 4.5% | 4.3% | 0.96 |
| 7 | Dragapult_Blaziken | 53.9 | 56.9 | 5-9 |  | 4.7% | 6.8% | 1.45 |
| 8 | Mega_Kangaskhan_Ogerpon (JP) | 53.6 | 56.2 | 5-9 |  | - | - | - |
| 9 | Alakazam_Dudunsparce | 51.7 | 48.8 | 7-11 |  | 4.8% | 4.3% | 0.90 |
| 10 | Dhelmise | 49.9 | 49.2 | 9-12 |  | 1.5% | 1.9% | 1.32 |
| 11 | Dragapult_Dusknoir | 49.2 | 52.7 | 9-12 |  | 7.5% | 8.7% | 1.17 |
| 12 | Ogerpon_Mega_Kangaskhan (JP) | 48.8 | 50.6 | 10-12 |  | - | - | - |
| 13 | Festival_Lead | 42.9 | 48.2 | 13-14 |  | 3.9% | 1.0% | 0.24 |
| 14 | Basic_Box | 42.6 | 42.4 | 13-15 |  | 6.8% | 5.3% | 0.78 |
| 15 | Raging_Bolt_Ogerpon | 39.5 | 39.8 | 14-17 |  | 4.1% | 4.8% | 1.18 |
| 16 | Alakazam_Dusknoir | 39.5 | 38.3 | 15-17 |  | 1.4% | 1.4% | 1.04 |
| 17 | Rocket_s_Honchkrow | 38.7 | 44.9 | 15-18 |  | 1.8% | 1.9% | 1.10 |
| 18 | N_s_Zoroark | 36.2 | 39.3 | 17-18 |  | 6.4% | 1.4% | 0.23 |
| 19 | Rocket_s_Mewtwo | 32.6 | 37.4 | 19-19 |  | 1.8% | 1.9% | 1.10 |
| 20 | Slowking | 11.3 | 12.6 | 20-20 |  | 4.4% | 6.3% | 1.43 |

## Bot strength vs real match win rate (Limitless online 2026-11-05..2026-11-09, 1588 players)

Bot strength here is weighted by the real online entry shares. The real WR includes mirrors, so popular decks are pulled toward 50%.

| archetype | bot win% (online-wtd) | real match WR | 95% | gap | entry share |
|---|---|---|---|---|---|
| Alakazam_Dusknoir | 44.0 | 54.5 | ±9.8 | -10.5 | 1.3% |
| N_s_Zoroark | 43.8 | 53.4 | ±6.6 | -9.6 | 2.6% |
| Crustle | 73.0 | 52.8 | ±6.4 | +20.2 | 2.9% |
| Dragapult_Dudunsparce | 58.2 | 52.5 | ±6.3 | +5.7 | 2.7% |
| Basic_Box | 45.6 | 52.2 | ±4.0 | -6.6 | 6.9% |
| Dragapult_Blaziken | 58.3 | 51.8 | ±7.5 | +6.5 | 2.0% |
| Festival_Lead | 49.4 | 51.7 | ±7.5 | -2.3 | 2.0% |
| Dragapult_Dusknoir | 51.8 | 51.0 | ±9.8 | +0.8 | 1.1% |
| Dragapult | 56.8 | 51.0 | ±3.9 | +5.9 | 7.6% |
| Rocket_s_Honchkrow | 46.5 | 50.6 | ±7.8 | -4.2 | 1.9% |
| Alakazam_Dudunsparce | 54.7 | 48.4 | ±5.0 | +6.3 | 4.5% |
| Dhelmise | 54.7 | 47.5 | ±5.8 | +7.1 | 3.7% |
| Slowking | 14.9 | 46.0 | ±4.9 | -31.1 | 5.2% |

Top-8 criterion (informational now): FAIL rho +0.34 [+0.08, +0.55]

## Rank agreement (Spearman, meta-weighted net strength vs real metric, 95% bootstrap CI)

| metric | rho | 95% CI | reliability (full) |
|---|---|---|---|
| conversion | +0.04 | [-0.24, +0.46] | +0.09 |
| conversion16 | -0.29 | [-0.49, +0.20] | -0.02 |
| pct | +0.38 | [-0.15, +0.66] | -0.23 |
| share | +0.19 | [+0.04, +0.37] | +0.87 |
| top8_share | +0.34 | [+0.08, +0.55] | +0.75 |

Matchup matrix: `matchups_net.csv`; all numbers: `analysis.json`, `verdict.json`.

META_CHECK FAIL: FAIL not checked (no search run); FAIL 31.6% of 190 cells outside 25-75%; FAIL rho +0.04 [-0.37, +0.51] over 13 archetypes; FAIL max |bot - real| = 31.1 pp (Slowking); spearman(top8_share) +0.34
