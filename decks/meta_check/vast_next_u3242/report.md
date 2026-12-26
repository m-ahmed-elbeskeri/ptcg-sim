# Meta check: vast_next_u3242

- checkpoint `py/python/train/runs/vast_next/day_snapshot.pt`, update 3242, pilot `net`
- 175,680 net games, 60 lists, 20 archetypes; seat 0 wins 50.1%, self-mirror seat 0 49.9%, draws 0.21%
- search run: 8,640 games over 9 archetypes (`search:py/python/train/runs/vast_next/day_snapshot.pt,mode=is,sims=32,leaves=4,batch=1024`)
- real side: 1368 published lists from 26 tournaments; JP archetypes without a comparable real metric (left out of the correlations): Mega_Kangaskhan_Ogerpon, Mega_Kangaskhan_Mega_Rayquaza, Ogerpon_Mega_Kangaskhan, Mega_Kangaskhan_Crustle

## Verdict

**FAIL** against the pass bar of `decks/meta_check/report.md` section 5.

| criterion | result | value |
|---|---|---|
| no archetype > 15 pp from its search-pilot strength | ok | max |search - net| = 2.5 pp (Basic_Box) over 9 archetypes |
| < 15% of archetype cells outside 25-75% | **FAIL** | 33.7% of 190 cells outside 25-75% |
| rho vs real match WR (Limitless online) >= 0.5 | **FAIL** | rho +0.02 [-0.37, +0.51] over 13 archetypes |
| no archetype > 15 pp from its real match WR | **FAIL** | max |bot - real| = 32.1 pp (Slowking) |

Flagged (likely misjudged by the net pilot; the deck builder leaves them out of its seeds and meta field when the check fails):

- Slowking: net strength 10% vs the field
- Mega_Kangaskhan_Crustle: net strength 76% vs the field
- Crustle: bot 76% vs real match WR 53%

## Strength vs the field (net pilot)

| # | archetype | win% meta-wtd | win% unwtd | rank 95% CI | search win% (gap) | share | top-8 share | conversion |
|---|---|---|---|---|---|---|---|---|
| 1 | Mega_Kangaskhan_Crustle (JP) | 75.8 | 70.1 | 1-1 |  | - | - | - |
| 2 | Crustle | 74.5 | 70.8 | 2-2 | 77.3 (-2.3) | 3.2% | 4.8% | 1.50 |
| 3 | Mega_Kangaskhan_Mega_Rayquaza (JP) | 65.8 | 70.7 | 3-3 |  | - | - | - |
| 4 | Hydrapple | 60.9 | 63.5 | 4-4 |  | 3.7% | 2.4% | 0.66 |
| 5 | Dragapult | 56.6 | 59.0 | 5-5 | 57.2 (+0.3) | 24.7% | 24.2% | 0.98 |
| 6 | Dragapult_Dudunsparce | 54.0 | 57.3 | 6-7 |  | 4.5% | 4.3% | 0.96 |
| 7 | Mega_Kangaskhan_Ogerpon (JP) | 52.5 | 56.0 | 6-7 |  | - | - | - |
| 8 | Alakazam_Dudunsparce | 50.3 | 47.6 | 8-11 | 52.5 (+0.7) | 4.8% | 4.3% | 0.90 |
| 9 | Dhelmise | 49.9 | 49.9 | 8-11 |  | 1.5% | 1.9% | 1.32 |
| 10 | Dragapult_Dusknoir | 49.5 | 52.9 | 8-11 | 50.1 (+0.7) | 7.5% | 8.7% | 1.17 |
| 11 | Dragapult_Blaziken | 49.2 | 53.8 | 8-12 | 52.2 (+1.3) | 4.7% | 6.8% | 1.45 |
| 12 | Ogerpon_Mega_Kangaskhan (JP) | 47.8 | 50.5 | 11-12 |  | - | - | - |
| 13 | Basic_Box | 44.3 | 43.7 | 13-13 | 45.7 (-2.5) | 6.8% | 5.3% | 0.78 |
| 14 | Raging_Bolt_Ogerpon | 40.6 | 41.6 | 14-15 |  | 4.1% | 4.8% | 1.18 |
| 15 | Festival_Lead | 40.3 | 46.8 | 14-15 |  | 3.9% | 1.0% | 0.24 |
| 16 | Alakazam_Dusknoir | 35.3 | 35.0 | 16-17 |  | 1.4% | 1.4% | 1.04 |
| 17 | Rocket_s_Honchkrow | 35.1 | 42.4 | 16-18 | 33.0 (-0.2) | 1.8% | 1.9% | 1.10 |
| 18 | N_s_Zoroark | 33.5 | 37.1 | 17-19 | 40.8 (-0.1) | 6.4% | 1.4% | 0.23 |
| 19 | Rocket_s_Mewtwo | 33.1 | 39.1 | 18-19 |  | 1.8% | 1.9% | 1.10 |
| 20 | Slowking | 10.3 | 12.2 | 20-20 | 10.7 (+0.7) | 4.4% | 6.3% | 1.43 |

## Bot strength vs real match win rate (Limitless online 2026-11-05..2026-11-09, 1588 players)

Bot strength here is weighted by the real online entry shares. The real WR includes mirrors, so popular decks are pulled toward 50%.

| archetype | bot win% (online-wtd) | real match WR | 95% | gap | entry share |
|---|---|---|---|---|---|
| Alakazam_Dusknoir | 40.2 | 54.5 | ±9.8 | -14.3 | 1.3% |
| N_s_Zoroark | 40.8 | 53.4 | ±6.6 | -12.6 | 2.6% |
| Crustle | 76.4 | 52.8 | ±6.4 | +23.6 | 2.9% |
| Dragapult_Dudunsparce | 57.8 | 52.5 | ±6.3 | +5.3 | 2.7% |
| Basic_Box | 47.3 | 52.2 | ±4.0 | -4.8 | 6.9% |
| Dragapult_Blaziken | 54.8 | 51.8 | ±7.5 | +3.1 | 2.0% |
| Festival_Lead | 47.6 | 51.7 | ±7.5 | -4.1 | 2.0% |
| Dragapult_Dusknoir | 52.7 | 51.0 | ±9.8 | +1.7 | 1.1% |
| Dragapult | 59.3 | 51.0 | ±3.9 | +8.4 | 7.6% |
| Rocket_s_Honchkrow | 43.6 | 50.6 | ±7.8 | -7.0 | 1.9% |
| Alakazam_Dudunsparce | 52.3 | 48.4 | ±5.0 | +3.9 | 4.5% |
| Dhelmise | 55.3 | 47.5 | ±5.8 | +7.8 | 3.7% |
| Slowking | 14.0 | 46.0 | ±4.9 | -32.1 | 5.2% |

Top-8 criterion (informational now): FAIL rho +0.36 [+0.11, +0.59]

## Rank agreement (Spearman, meta-weighted net strength vs real metric, 95% bootstrap CI)

| metric | rho | 95% CI | reliability (full) |
|---|---|---|---|
| conversion | +0.03 | [-0.25, +0.49] | +0.09 |
| conversion16 | -0.29 | [-0.50, +0.24] | -0.02 |
| pct | +0.37 | [-0.16, +0.66] | -0.23 |
| share | +0.20 | [+0.06, +0.37] | +0.87 |
| top8_share | +0.36 | [+0.11, +0.59] | +0.75 |

Matchup matrix: `matchups_net.csv`; all numbers: `analysis.json`, `verdict.json`.

META_CHECK FAIL: ok max |search - net| = 2.5 pp (Basic_Box) over 9 archetypes; FAIL 33.7% of 190 cells outside 25-75%; FAIL rho +0.02 [-0.37, +0.51] over 13 archetypes; FAIL max |bot - real| = 32.1 pp (Slowking); spearman(top8_share) +0.36
