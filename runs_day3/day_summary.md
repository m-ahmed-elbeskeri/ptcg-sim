# Day summary: vast_next2_u5047

## Phases

| phase | planned end | finished |
|---|---|---|
| start | 2026-11-11 23:57 | |
| A training | 2026-11-12 12:01 | 2026-11-12 11:52 |
| B meta check | 2026-11-12 14:20 | 2026-11-12 13:50 |
| C deck builder | 2026-11-12 22:49 | 2026-11-12 19:28 |
| instance stop | 2026-11-12 23:09 | 2026-11-12 22:05 (summary written) |

## Training eval (`py/python/train/runs/vast_next2/eval.csv`; day started at update 3754)

| opponent | start (update) | end (update) | change |
|---|---|---|---|
| heuristic | 89.5% [87-91] (u3804) | 91.0% [89-93] (u5382) | +1.6 pp |
| random | 99.2% [98-100] (u3804) | 99.8% [99-100] (u5382) | +0.6 pp |
| greedy:1 | 87.5% [85-89] (u3804) | 89.8% [88-92] (u5382) | +2.4 pp |

## Behaviour (pilot-audit indicators, first -> last eval)

(u3804 -> u5382, 32 evals; watch: crustle_ex_attacks_wasted should fall, slowking_seek_per_game rise)

| indicator | first | last |
|---|---|---|
| crustle_ex_attacks_wasted ** | 0.398 | 0.718 |
| slowking_seek_per_game ** | 0.000 | 0.031 |
| honchkrow_mimicry_rate ** | 0.000 | 0.000 |
| honchkrow_rf_ex_short ** | 0.288 | 0.425 |
| crustle_games | 32.000 | 32.000 |
| crustle_win | 0.562 | 0.781 |
| crustle_opp_attacks | 219.000 | 327.000 |
| crustle_ex_into_crustle | 0.169 | 0.459 |
| crustle_boss | 35.000 | 27.000 |
| crustle_boss_on_crustle | 0.429 | 0.333 |
| slowking_games | 32.000 | 32.000 |
| slowking_win | 0.094 | 0.062 |
| slowking_seek_offered_per_game | 0.000 | 0.125 |
| slowking_engine_discards_per_game | 1.969 | 1.500 |
| honchkrow_games | 32.000 | 32.000 |
| honchkrow_win | 0.094 | 0.125 |
| honchkrow_rf_per_game | 2.719 | 2.312 |
| honchkrow_rf_discards_ex | 4.385 | 3.600 |
| honchkrow_rf_discards_nonex | 2.286 | 2.294 |
| honchkrow_rf_nonex_overkill | 0.114 | 0.206 |

League at the end (mean of the last 20 updates, u5382): share_self 0.500, share_snap 0.280, share_exp 0.200, share_heuristic 0.005, share_greedy:1 0.005, share_greedy:2 0.005, share_random 0.005, wr_exp_crustle 0.345

## Meta check

**FAIL** (update 5047): Spearman vs top-8 share +0.43 [+0.12, +0.60], vs share +0.17

- ok: no archetype > 15 pp from its search-pilot strength -- max |search - net| = 9.5 pp (Rocket_s_Honchkrow) over 9 archetypes
- FAIL: < 15% of archetype cells outside 25-75% -- 31.1% of 190 cells outside 25-75%
- FAIL: rho vs real match WR (Limitless online) >= 0.5 -- rho +0.24 [-0.16, +0.52] over 15 archetypes
- FAIL: no archetype > 15 pp from its real match WR -- max |bot - real| = 29.9 pp (Slowking)
- Spearman vs real match WR (Limitless online 2026-11-07..2026-11-11, 2844 players, 15 archetypes): +0.24 [-0.16, +0.52]; largest gaps: Slowking -30 pp, Crustle +23 pp, Dhelmise +11 pp, Rocket_s_Honchkrow -10 pp
- flagged: Slowking (net strength 11% vs the field); Crustle (bot 75% vs real match WR 52%)

Report: `decks/meta_check/vast_next2_u5047/report.md`

## Deck builder


> **Results may be biased.** The meta check of this checkpoint did not pass (FAIL): the net pilot misjudges some archetypes, so the builder may favour decks the net plays well (or cannot play against) rather than strong decks. Flagged (kept in the field at their real online share, not excluded): Crustle, Slowking. Trust only decks that beat their seed under every pilot below.

vast_next2_u5047_final: pilot update 5382, 35 generations, 3,068,640 games, 6957 decks; rounds: vast_next2_u5047_r0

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

Final raw-net ranking:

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
| (best human seed) | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 65.5% | ±1.9 | 73.1% ±1.6 | |

Report: `decks/built/vast_next2_u5047/report.md`

## Pilot gap (tools/pilot_gap.py; gaps in points, 95% intervals)

### Before the day (drove the distill worker's decks)

`decks/distill_next.json`: meta check `None` (update None), online None

| archetype | reality gap (real - bot WR) | search gain (search - net WR) | distill weight | |
|---|---|---|---|---|

### After this day's meta check

`decks/meta_check/vast_next2_u5047/pilot_gap.json`: meta check `decks/meta_check/vast_next2_u5047` (update 5047), online 2026-11-07..2026-11-11

| archetype | reality gap (real - bot WR) | search gain (search - net WR) | distill weight | |
|---|---|---|---|---|
| Slowking | +29.9 [+26.2, +33.9] | -2.2 [-5.2, +1.2] | 0.5 | **distill** |
| Crustle | -22.9 [-28.2, -17.7] | -6.6 [-11.3, -1.9] |  | exploiter target |
| Rocket_s_Honchkrow | +10.2 [+3.8, +16.6] | +10.9 [+5.9, +15.5] | 0.5 | **distill** |
| Dhelmise | -10.7 [-15.7, -5.8] |  |  | exploiter target |
| N_s_Zoroark | +9.8 [+4.6, +14.7] | +4.9 [-0.7, +10.7] |  |  |
| Alakazam_Dusknoir | +9.7 [+2.4, +17.6] |  |  |  |
| Dragapult | -8.1 [-11.1, -5.1] | -0.1 [-5.3, +5.1] |  |  |
| Dragapult_Dusknoir | -7.5 [-14.9, +0.1] | +4.0 [-1.3, +9.1] |  |  |
| Dragapult_Blaziken | -6.7 [-12.6, -0.6] | +6.1 [+0.5, +11.8] |  |  |
| Dragapult_Dudunsparce | -5.9 [-10.7, -1.3] |  |  |  |
| Basic_Box | +0.5 [-2.9, +4.2] | -5.1 [-10.4, +0.1] |  |  |
| Festival_Lead | +3.9 [-1.9, +9.9] |  |  |  |
| Raging_Bolt_Ogerpon | -3.4 [-13.6, +6.4] |  |  |  |
| Alakazam_Dudunsparce | -2.0 [-6.1, +2.0] | +1.4 [-3.8, +6.5] |  |  |

## Search distillation worker

output `py/python/train/runs/distill/vast_next2`: 0 files, 0.0 MB

> Caveat (distill-branch smoke): at 16-64 sims the search does NOT find Slowking's Seek Inspiration (it follows the value net into other lines); the worker runs at --sims 128 and the trainer's distill weight is low. Check the Seek Inspiration counters in worker.csv before raising it.

trainer distill columns (last update): distill_ce , distill_kl , distill_value , distill_samples , distill_age , distill_shards , distill_s 

## Exploiter rotation (one exploiter at a time)

    [2026-11-11 23:57:46] phase A: 4 exploiters rotating every 120 min from 00:02; trainer alone first
    [2026-11-12 00:02:48] start nx2_crustle (slot 1, until 02:02, CUDA graphs on, GPU free 17279 MB); trainer sps before 11134 u3771
    [2026-11-12 02:02:59] stop nx2_crustle after 2h00m (5341 updates logged in total, snapshots nx2_crustle: 11, league dir: 11); trainer sps 2842 u4144
    [2026-11-12 02:03:00] start nx2_main (slot 2, until 04:03, CUDA graphs on, GPU free 15055 MB); trainer sps before 2842 u4144
    [2026-11-12 04:03:29] stop nx2_main after 2h00m (6600 updates logged in total, snapshots nx2_main: 0, league dir: 11); trainer sps 3448 u4320
    [2026-11-12 04:03:30] start nx2_crustle (slot 3, until 06:03, CUDA graphs on, GPU free 14975 MB); trainer sps before 3448 u4320
    [2026-11-12 06:03:41] stop nx2_crustle after 2h00m (12719 updates logged in total, snapshots nx2_crustle: 27, league dir: 27); trainer sps 2549 u4477
    [2026-11-12 06:03:42] start nx2_pilot (slot 4, until 08:03, CUDA graphs on, GPU free 15193 MB); trainer sps before 2549 u4477
    [2026-11-12 08:03:53] stop nx2_pilot after 2h00m (7266 updates logged in total, snapshots nx2_pilot: 48, league dir: 75); trainer sps 2028 u4607
    [2026-11-12 08:03:55] start nx2_crustle (slot 5, until 10:03, CUDA graphs on, GPU free 15331 MB); trainer sps before 2028 u4607
    [2026-11-12 10:04:05] stop nx2_crustle after 2h00m (20415 updates logged in total, snapshots nx2_crustle: 45, league dir: 93); trainer sps 2546 u4745
    [2026-11-12 10:04:06] start nx2_main (slot 6, until 12:04, CUDA graphs on, GPU free 15089 MB); trainer sps before 2546 u4745
    [2026-11-12 11:52:14] phase A end: stopping nx2_main with the others; trainer sps 8893

trainer sps samples (71; first / last):
    [2026-11-12 00:10:48] sps trainer 8819 u3804 exploiter nx2_crustle distill up gpu 19052 MiB, 32607 MiB, 99 %
    [2026-11-12 11:50:14] sps trainer 8715 u5038 exploiter nx2_main distill up gpu 15316 MiB, 32607 MiB, 97 %

## torch.compile (ppo.compile)

    [compile] rollout forward (4096 rows): eager 15.7 ms, compiled 12.4 ms (1.27x; first call incl. compile 16s) -> compiled
    [compile] train step (minibatch 2048): CUDA graphs 27.1 ms, compiled 30.9 ms (0.87x; first call incl. compile 31s) -> CUDA graphs
    [compile] rollout forward (4096 rows): eager 20.0 ms, compiled 13.9 ms (1.43x; first call incl. compile 3s) -> compiled
    [compile] train step (minibatch 2048): CUDA graphs 35.3 ms, compiled 33.7 ms (1.05x; first call incl. compile 4s) -> compiled

## Errors / warnings in day.log: 5

    [2026-11-11 23:58:46]   ERROR distill worker not running (exit ): restart 1/3
    [2026-11-12 10:54:10]   ERROR trainer not running (exit ?): restart 1/3 (resumes latest.pt)
    [2026-11-12 16:03:13]   ERROR cotrain exit 1 without a final report (try 1/3): retrying the final build only
    [2026-11-12 19:28:01]   ERROR day_summary.py failed
    WARNING: You are running a deprecated version of the Vast.ai CLI (vast.py).
