# Meta check: vast_next2_u5047

- checkpoint `py/python/train/runs/vast_next2/day_snapshot.pt`, update 5047, pilot `net`
- 175,680 net games, 60 lists, 20 archetypes; seat 0 wins 50.6%, self-mirror seat 0 50.3%, draws 0.16%
- search run: 1,728 games over 9 archetypes (`search:py/python/train/runs/vast_next2/day_snapshot.pt,mode=is,sims=128,leaves=4,batch=1024`)
- real side: 1368 published lists from 26 tournaments; JP archetypes without a comparable real metric (left out of the correlations): Mega_Kangaskhan_Ogerpon, Mega_Kangaskhan_Mega_Rayquaza, Ogerpon_Mega_Kangaskhan, Mega_Kangaskhan_Crustle

## Verdict

**FAIL** against the pass bar of `decks/meta_check/report.md` section 5.

| criterion | result | value |
|---|---|---|
| no archetype > 15 pp from its search-pilot strength | ok | max |search - net| = 9.5 pp (Rocket_s_Honchkrow) over 9 archetypes |
| < 15% of archetype cells outside 25-75% | **FAIL** | 31.1% of 190 cells outside 25-75% |
| rho vs real match WR (Limitless online) >= 0.5 | **FAIL** | rho +0.24 [-0.16, +0.52] over 15 archetypes |
| no archetype > 15 pp from its real match WR | **FAIL** | max |bot - real| = 29.9 pp (Slowking) |

Flagged (likely misjudged by the net pilot; the deck builder leaves them out of its seeds and meta field when the check fails):

- Slowking: net strength 11% vs the field
- Crustle: bot 75% vs real match WR 52%

## Strength vs the field (net pilot)

| # | archetype | win% meta-wtd | win% unwtd | rank 95% CI | search win% (gap) | share | top-8 share | conversion |
|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Kangaskhan_Crustle (JP) | 71.5 | 67.2 | 1-2 |  | - | - | - |
| 2 | Crustle | 70.9 | 67.4 | 1-2 | 71.0 (-4.4) | 3.2% | 4.8% | 1.50 |
| 3 | Mega_Kangaskhan_Mega_Rayquaza (JP) | 67.0 | 70.7 | 3-3 |  | - | - | - |
| 4 | Hydrapple | 62.4 | 65.1 | 4-4 |  | 3.7% | 2.4% | 0.66 |
| 5 | Dragapult | 55.4 | 57.5 | 5-7 | 55.4 (-1.3) | 24.7% | 24.2% | 0.98 |
| 6 | Dragapult_Dudunsparce | 54.8 | 57.2 | 5-7 |  | 4.5% | 4.3% | 0.96 |
| 7 | Mega_Kangaskhan_Ogerpon (JP) | 54.8 | 57.2 | 5-7 |  | - | - | - |
| 8 | Dragapult_Blaziken | 52.7 | 57.2 | 8-9 | 59.7 (+6.1) | 4.7% | 6.8% | 1.45 |
| 9 | Dhelmise | 51.8 | 51.1 | 8-9 |  | 1.5% | 1.9% | 1.32 |
| 10 | Dragapult_Dusknoir | 49.9 | 52.7 | 10-10 | 52.5 (+2.2) | 7.5% | 8.7% | 1.17 |
| 11 | Alakazam_Dudunsparce | 47.7 | 44.4 | 11-13 | 50.8 (+0.2) | 4.8% | 4.3% | 0.90 |
| 12 | Ogerpon_Mega_Kangaskhan (JP) | 47.1 | 50.3 | 11-13 |  | - | - | - |
| 13 | Basic_Box | 46.0 | 44.7 | 12-13 | 41.2 (-6.5) | 6.8% | 5.3% | 0.78 |
| 14 | Raging_Bolt_Ogerpon | 42.3 | 42.0 | 14-14 |  | 4.1% | 4.8% | 1.18 |
| 15 | Festival_Lead | 39.9 | 44.8 | 15-15 |  | 3.9% | 1.0% | 0.24 |
| 16 | Rocket_s_Honchkrow | 37.0 | 42.8 | 16-17 | 45.4 (+9.5) | 1.8% | 1.9% | 1.10 |
| 17 | Alakazam_Dusknoir | 36.4 | 37.3 | 16-17 |  | 1.4% | 1.4% | 1.04 |
| 18 | Rocket_s_Mewtwo | 34.6 | 40.8 | 18-19 |  | 1.8% | 1.9% | 1.10 |
| 19 | N_s_Zoroark | 33.9 | 36.9 | 18-19 | 45.8 (+6.2) | 6.4% | 1.4% | 0.23 |
| 20 | Slowking | 11.2 | 12.6 | 20-20 | 10.1 (-2.5) | 4.4% | 6.3% | 1.43 |

## Bot strength vs real match win rate (Limitless online 2026-11-07..2026-11-11, 2844 players)

Bot strength here is weighted by the real online entry shares. The real WR includes mirrors, so popular decks are pulled toward 50%.

| archetype | bot win% (online-wtd) | real match WR | 95% | gap | entry share |
|---|---|---|---|---|---|
| Rocket_s_Honchkrow | 43.5 | 53.7 | ±6.1 | -10.2 | 1.7% |
| Dragapult_Dudunsparce | 58.8 | 53.0 | ±4.6 | +5.9 | 2.8% |
| Alakazam_Dusknoir | 43.2 | 52.9 | ±7.8 | -9.7 | 1.2% |
| Dragapult_Blaziken | 58.6 | 51.9 | ±6.0 | +6.7 | 1.8% |
| Crustle | 74.7 | 51.8 | ±5.2 | +22.9 | 2.4% |
| N_s_Zoroark | 41.6 | 51.4 | ±4.9 | -9.8 | 2.8% |
| Dragapult | 58.7 | 50.6 | ±2.9 | +8.1 | 7.9% |
| Festival_Lead | 46.6 | 50.5 | ±5.9 | -3.9 | 1.9% |
| Basic_Box | 49.7 | 50.2 | ±3.3 | -0.5 | 6.3% |
| Alakazam_Dudunsparce | 51.5 | 49.5 | ±4.1 | +2.0 | 3.8% |
| Dhelmise | 57.9 | 47.2 | ±4.8 | +10.7 | 3.0% |
| Dragapult_Dusknoir | 53.4 | 46.0 | ±7.4 | +7.5 | 1.2% |
| Slowking | 15.1 | 45.0 | ±3.8 | -29.9 | 5.0% |
| Rocket_s_Mewtwo | 43.5 | 44.6 | ±10.7 | -1.1 | 0.5% |
| Raging_Bolt_Ogerpon | 47.7 | 44.2 | ±10.0 | +3.4 | 0.7% |

Top-8 criterion (informational now): FAIL rho +0.43 [+0.12, +0.60]

## Rank agreement (Spearman, meta-weighted net strength vs real metric, 95% bootstrap CI)

| metric | rho | 95% CI | reliability (full) |
|---|---|---|---|
| conversion | +0.15 | [-0.19, +0.54] | +0.09 |
| conversion16 | -0.16 | [-0.42, +0.26] | -0.02 |
| pct | +0.39 | [-0.11, +0.66] | -0.23 |
| share | +0.17 | [+0.02, +0.36] | +0.87 |
| top8_share | +0.43 | [+0.12, +0.60] | +0.75 |

Matchup matrix: `matchups_net.csv`; all numbers: `analysis.json`, `verdict.json`.

META_CHECK FAIL: ok max |search - net| = 9.5 pp (Rocket_s_Honchkrow) over 9 archetypes; FAIL 31.1% of 190 cells outside 25-75%; FAIL rho +0.24 [-0.16, +0.52] over 15 archetypes; FAIL max |bot - real| = 29.9 pp (Slowking); spearman(top8_share) +0.43
