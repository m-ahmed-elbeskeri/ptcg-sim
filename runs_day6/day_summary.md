# Day summary: vast_next5_u12373

## Phases

| phase | planned end | finished |
|---|---|---|
| start | 2026-11-15 15:33 | |
| A training | 2026-11-16 03:37 | 2026-11-16 03:28 |
| B meta check | 2026-11-16 03:37 | 2026-11-16 03:29 |
| C deck builder | 2026-11-16 14:25 | 2026-11-16 08:37 |
| instance stop | 2026-11-16 14:45 | 2026-11-16 08:37 (summary written) |

## Training eval (`py/python/train/runs/vast_next5/eval.csv`; day started at update 9161)

| opponent | start (update) | end (update) | change |
|---|---|---|---|
| heuristic | 94.1% [92-95] (u9211) | 94.4% [93-96] (u12500) | +0.3 pp |
| random | 100.0% [100-100] (u9211) | 99.9% [99-100] (u12500) | -0.1 pp |
| greedy:1 | 92.8% [91-94] (u9211) | 94.1% [93-95] (u12500) | +1.4 pp |

## Behaviour (pilot-audit indicators, first -> last eval)

(u9211 -> u12500, 67 evals; watch: crustle_ex_attacks_wasted should fall, slowking_seek_per_game rise)

| indicator | first | last |
|---|---|---|
| crustle_ex_attacks_wasted ** | 0.570 | 0.753 |
| slowking_seek_per_game ** | 0.000 | 0.000 |
| honchkrow_mimicry_rate ** | 0.000 | 0.000 |
| honchkrow_rf_ex_short ** | 0.306 | 0.186 |
| crustle_games | 32.000 | 32.000 |
| crustle_win | 0.719 | 0.844 |
| crustle_opp_attacks | 244.000 | 418.000 |
| crustle_ex_into_crustle | 0.234 | 0.531 |
| crustle_boss | 53.000 | 45.000 |
| crustle_boss_on_crustle | 0.642 | 0.222 |
| slowking_games | 32.000 | 32.000 |
| slowking_win | 0.031 | 0.156 |
| slowking_seek_offered_per_game | 0.000 | 0.062 |
| slowking_engine_discards_per_game | 2.031 | 1.438 |
| honchkrow_games | 32.000 | 32.000 |
| honchkrow_win | 0.188 | 0.281 |
| honchkrow_rf_per_game | 2.469 | 2.188 |
| honchkrow_rf_discards_ex | 4.694 | 5.116 |
| honchkrow_rf_discards_nonex | 2.133 | 1.370 |
| honchkrow_rf_nonex_overkill | 0.033 | 0.000 |

League at the end (mean of the last 20 updates, u12500): share_self 0.557, share_snap 0.312, share_exp 0.111, share_heuristic 0.005, share_greedy:1 0.005, share_greedy:2 0.005, share_random 0.005, wr_exp_crustle 0.420, wr_exp_pilot 0.283

## Meta check

no verdict (SKIPPED)

## Deck builder


> Meta check skipped (META_CHECK=0).
vast_next5_u12373_final: pilot update 12500, 54 generations, 4,568,940 games, 10605 decks; rounds: vast_next5_u12373_r0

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

Final raw-net ranking:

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
| (best human seed) | Ogerpon_Meganium_Hydrapple (online-6ae901a/01) | human seed | 0 (human) | 62.6% | ±1.9 | 68.5% ±1.7 | |

Report: `decks/built/vast_next5_u12373/report.md`

## Pilot gap (tools/pilot_gap.py; gaps in points, 95% intervals)

### Before the day (drove the distill worker's decks)

`decks/pilot_gap.json`: meta check `decks/meta_check/vast_next3_u5969` (update 5969), online 2026-11-07..2026-11-11

| archetype | reality gap (real - bot WR) | search gain (search - net WR) | distill weight | |
|---|---|---|---|---|
| Slowking | +31.7 [+28.0, +35.6] | -1.9 [-3.3, -0.3] | 1.0 | **distill** |
| Crustle | -22.1 [-27.3, -16.8] | -0.2 [-2.2, +2.0] |  | exploiter target |
| Dragapult | -9.0 [-12.0, -5.9] | -1.1 [-3.5, +1.3] |  |  |
| Dhelmise | -8.2 [-13.2, -3.4] |  |  |  |
| Dragapult_Blaziken | -7.7 [-13.5, -1.6] | -1.0 [-3.6, +1.6] |  |  |
| N_s_Zoroark | +7.7 [+2.6, +12.5] | +2.4 [-0.3, +4.9] |  |  |
| Alakazam_Dudunsparce | -7.1 [-11.3, -2.9] | -1.2 [-3.7, +1.3] |  |  |
| Dragapult_Dusknoir | -6.2 [-13.5, +1.2] | +0.4 [-2.2, +3.1] |  |  |
| Dragapult_Dudunsparce | -4.6 [-9.5, -0.1] |  |  |  |
| Basic_Box | +4.5 [+1.1, +8.1] | +2.2 [-0.4, +4.6] |  |  |
| Alakazam_Dusknoir | +4.5 [-3.0, +12.2] |  |  |  |
| Festival_Lead | +3.6 [-2.1, +9.6] |  |  |  |
| Rocket_s_Honchkrow | +3.2 [-3.1, +9.8] | +2.1 [-0.3, +4.4] |  |  |
| Rocket_s_Mewtwo | +2.0 [-8.7, +12.9] |  |  |  |

### After this day's meta check

no pilot gap (not run)

## Search distillation worker

output `py/python/train/runs/distill/vast_next5`: 264 files, 189.3 MB

worker.csv: 700 rows; last: time 2026-11-16 03:28:11, wall_s 42854, ckpt_update 12360, games 12, games_per_h 690.53, decisions 1569, decisions_per_s 25.08, decisions_total 1109689, games_total 7514, shards_total 263, visit_entropy 0.8579, prior_entropy 0.46922, agree_argmax 0.9471, gpu_duty 0.24998, gpu_s 15.639, search_s 38.619, sleep_s 23.027, target_rows 835, target_win 0.66667, seek_inspiration_offered 0, seek_inspiration_search 0, seek_inspiration_net_argmax 0, rocket_feathers_offered 28, rocket_feathers_search 8

> Caveat (distill-branch smoke): at 16-64 sims the search does NOT find Slowking's Seek Inspiration (it follows the value net into other lines); the worker runs at --sims 128 and the trainer's distill weight is low. Check the Seek Inspiration counters in worker.csv before raising it.

last worker log lines:

        return func(*args, **kwargs)
               ^^^^^^^^^^^^^^^^^^^^^
      File "/workspace/PokemonTCG/py/python/search/puct.py", line 76, in __call__
        probs[ch, :a] = p.cpu().numpy()
                        ^^^^^^^
    KeyboardInterrupt

trainer distill columns (last update): distill_ce , distill_kl , distill_value , distill_samples , distill_age , distill_shards , distill_s 

## Exploiter rotation (one exploiter at a time)

    [2026-11-15 08:56:32] stop nx4_main after 1h00m (9984 updates logged in total, snapshots nx4_main: 0, league dir: 40); trainer sps 11015 u8680
    [2026-11-15 08:56:33] start nx4_crustle (slot 11, until 09:56, CUDA graphs on, GPU free 18475 MB); trainer sps before 11015 u8680
    [2026-11-15 09:56:39] stop nx4_crustle after 1h00m (10689 updates logged in total, snapshots nx4_crustle: 23, league dir: 46); trainer sps 10044 u8946
    [2026-11-15 09:56:41] start nx4_pilot (slot 12, until 10:56, CUDA graphs on, GPU free 18471 MB); trainer sps before 10044 u8946
    [2026-11-15 10:44:43] phase A end: stopping nx4_pilot with the others; trainer sps 10204
    [2026-11-15 15:33:52] phase A: 3 exploiters rotating every 60 min from 15:38; trainer alone first
    [2026-11-15 15:38:53] start nx5_main (slot 1, until 16:38, CUDA graphs on, GPU free 19499 MB); trainer sps before 13418 u9190
    [2026-11-15 16:38:59] stop nx5_main after 1h00m (2545 updates logged in total, snapshots nx5_main: 0, league dir: 6); trainer sps 10532 u9466
    [2026-11-15 16:39:00] start nx5_crustle (slot 2, until 17:39, CUDA graphs on, GPU free 18987 MB); trainer sps before 10532 u9466
    [2026-11-15 17:39:06] stop nx5_crustle after 1h00m (2681 updates logged in total, snapshots nx5_crustle: 5, league dir: 11); trainer sps 10071 u9737
    [2026-11-15 17:39:08] start nx5_pilot (slot 3, until 18:39, CUDA graphs on, GPU free 18369 MB); trainer sps before 10071 u9737
    [2026-11-15 18:39:14] stop nx5_pilot after 1h00m (2654 updates logged in total, snapshots nx5_pilot: 7, league dir: 18); trainer sps 10016 u10005
    [2026-11-15 18:39:15] start nx5_main (slot 4, until 19:39, CUDA graphs on, GPU free 18337 MB); trainer sps before 10016 u10005
    [2026-11-15 19:39:21] stop nx5_main after 1h00m (5099 updates logged in total, snapshots nx5_main: 0, league dir: 18); trainer sps 10159 u10276
    [2026-11-15 19:39:23] start nx5_crustle (slot 5, until 20:39, CUDA graphs on, GPU free 18489 MB); trainer sps before 10159 u10276
    [2026-11-15 20:39:29] stop nx5_crustle after 1h00m (5374 updates logged in total, snapshots nx5_crustle: 11, league dir: 24); trainer sps 10291 u10546
    [2026-11-15 20:39:30] start nx5_pilot (slot 6, until 21:39, CUDA graphs on, GPU free 18487 MB); trainer sps before 10291 u10546
    [2026-11-15 21:39:37] stop nx5_pilot after 1h00m (5364 updates logged in total, snapshots nx5_pilot: 14, league dir: 31); trainer sps 10321 u10812
    [2026-11-15 21:39:38] start nx5_main (slot 7, until 22:39, CUDA graphs on, GPU free 18665 MB); trainer sps before 10321 u10812
    [2026-11-15 22:39:44] stop nx5_main after 1h00m (7617 updates logged in total, snapshots nx5_main: 0, league dir: 31); trainer sps 10348 u11085
    [2026-11-15 22:39:46] start nx5_crustle (slot 8, until 23:39, CUDA graphs on, GPU free 18483 MB); trainer sps before 10348 u11085
    [2026-11-15 23:39:52] stop nx5_crustle after 1h00m (8103 updates logged in total, snapshots nx5_crustle: 17, league dir: 37); trainer sps 10286 u11353
    [2026-11-15 23:39:53] start nx5_pilot (slot 9, until 00:39, CUDA graphs on, GPU free 18479 MB); trainer sps before 10286 u11353
    [2026-11-16 00:40:00] stop nx5_pilot after 1h00m (8109 updates logged in total, snapshots nx5_pilot: 20, league dir: 43); trainer sps 10233 u11620
    [2026-11-16 00:40:01] start nx5_main (slot 10, until 01:40, CUDA graphs on, GPU free 18479 MB); trainer sps before 11041 u11620
    [2026-11-16 01:40:07] stop nx5_main after 1h00m (10174 updates logged in total, snapshots nx5_main: 0, league dir: 43); trainer sps 10152 u11893
    [2026-11-16 01:40:08] start nx5_crustle (slot 11, until 02:40, CUDA graphs on, GPU free 18477 MB); trainer sps before 10152 u11893
    [2026-11-16 02:40:15] stop nx5_crustle after 1h00m (10869 updates logged in total, snapshots nx5_crustle: 23, league dir: 49); trainer sps 10182 u12161
    [2026-11-16 02:40:16] start nx5_pilot (slot 12, until 03:40, CUDA graphs on, GPU free 18477 MB); trainer sps before 10182 u12161
    [2026-11-16 03:28:19] phase A end: stopping nx5_pilot with the others; trainer sps 10142

trainer sps samples (213; first / last):
    [2026-11-13 21:50:32] sps trainer 10598 u3804 exploiter nx3_main distill up gpu 15166 MiB, 32607 MiB, 99 %
    [2026-11-16 03:20:18] sps trainer 10130 u12337 exploiter nx5_pilot distill up gpu 16340 MiB, 32607 MiB, 99 %

## torch.compile (ppo.compile)

    [compile] rollout forward (4096 rows): eager 18.8 ms, compiled 13.1 ms (1.44x; first call incl. compile 2s) -> compiled
    [compile] train step (minibatch 2048): CUDA graphs 28.4 ms, compiled 22.8 ms (1.25x; first call incl. compile 3s) -> compiled

## Errors / warnings in day.log: 14

    [2026-11-14 01:10:56]   ERROR trainer not running (exit ?): restart 1/3 (resumes latest.pt)
    [2026-11-14 15:28:36] chain_day5:   WARN day 4 summary failed
    [2026-11-14 15:29:42]   ERROR trainer not running (exit 1): restart 1/3 (resumes latest.pt)
    [2026-11-14 15:29:43]   ERROR distill worker not running (exit 1): restart 1/3
    [2026-11-14 15:30:44]   ERROR trainer not running (exit 1): restart 2/3 (resumes latest.pt)
    [2026-11-14 15:30:45]   ERROR distill worker not running (exit 1): restart 2/3
    [2026-11-14 15:31:46]   ERROR trainer not running (exit 1): restart 3/3 (resumes latest.pt)
    [2026-11-14 15:31:47]   ERROR distill worker not running (exit 1): restart 3/3
    [2026-11-14 15:32:48]   ERROR trainer died 4 times (last exit 1): phase A ends early
    [2026-11-14 15:32:49]   ERROR h2h failed (see /workspace/day_h2h.log)
    [2026-11-14 15:32:49]   ERROR cotrain exit 1 without a final report (try 1/3): retrying the final build only
    [2026-11-14 15:32:50]   ERROR cotrain exit 1 without a final report (try 2/3): retrying the final build only
    [2026-11-14 15:32:50]   ERROR cotrain exit 1 without a final report (try 3/3): retrying the final build only
    WARNING: You are running a deprecated version of the Vast.ai CLI (vast.py).
