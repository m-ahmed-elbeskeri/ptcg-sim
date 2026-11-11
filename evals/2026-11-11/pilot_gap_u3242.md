# Pilot gap: decks/meta_check/vast_next_u3242

- net round robin: update 3242, 175,680 games; search: `search:py/python/train/runs/vast_next/day_snapshot.pt,mode=is,sims=32,leaves=4,batch=1024`
- real side: decks/limitless_online/meta.json (2026-11-05..2026-11-09, 1588 players, >= 60 matches); 2000 bootstrap samples, 95% intervals
- distill flag: search gain lower bound >= 0 and >= 8 pts, or reality gap >= 10 pts with lower bound > 0. Overrated (reality gap <= -10 pts, upper bound < 0) -> exploiter targets

| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |
|---|---|---|---|---|---|---|---|---|
| Dragapult | 7.6% | 51.0 | 59.3 | -8.4 [-12.4, -4.3] | 62.3 | 62.9 | +0.6 [-2.2, +3.4] |  |
| Basic_Box | 6.9% | 52.2 | 47.3 | +4.8 [+0.7, +9.1] | 47.6 | 46.4 | -1.2 [-4.0, +1.6] |  |
| Slowking | 5.2% | 46.0 | 14.0 | +32.1 [+27.4, +37.0] | 8.0 | 7.8 | -0.2 [-1.8, +1.4] | **distill** |
| Alakazam_Dudunsparce | 4.5% | 48.4 | 52.3 | -3.9 [-8.9, +1.1] | 59.1 | 59.9 | +0.7 [-2.0, +3.6] |  |
| Dhelmise | 3.7% | 47.5 | 55.3 | -7.8 [-13.7, -1.5] |  |  |   |  |
| Crustle | 2.9% | 52.8 | 76.4 | -23.6 [-29.7, -17.1] | 83.1 | 80.5 | -2.7 [-4.9, -0.5] | exploiter target |
| Dragapult_Dudunsparce | 2.7% | 52.5 | 57.8 | -5.3 [-12.1, +1.0] |  |  |   |  |
| N_s_Zoroark | 2.6% | 53.4 | 40.8 | +12.6 [+5.9, +19.1] | 46.3 | 49.1 | +2.8 [-0.1, +5.7] | **distill** |
| Dragapult_Blaziken | 2.0% | 51.8 | 54.8 | -3.1 [-10.4, +4.5] | 56.5 | 57.6 | +1.1 [-1.8, +4.0] |  |
| Festival_Lead | 2.0% | 51.7 | 47.6 | +4.1 [-3.4, +11.5] |  |  |   |  |
| Rocket_s_Honchkrow | 1.9% | 50.6 | 43.6 | +7.0 [-1.0, +14.8] | 46.3 | 45.6 | -0.6 [-3.4, +2.0] |  |
| Alakazam_Dusknoir | 1.3% | 54.5 | 40.2 | +14.3 [+4.6, +24.5] |  |  |   | **distill** |
| Dragapult_Dusknoir | 1.1% | 51.0 | 52.7 | -1.7 [-11.5, +8.4] | 54.3 | 54.5 | +0.2 [-2.6, +3.1] |  |
| Raging_Bolt_Ogerpon | 0.8% |  | 44.7 |   |  |  |   |  |
| Rocket_s_Mewtwo | 0.6% |  | 42.3 |   |  |  |   |  |
| Hydrapple | - |  | 63.9 |   |  |  |   |  |
| Mega_Kangaskhan_Ogerpon | - |  | 58.4 |   |  |  |   |  |
| Mega_Kangaskhan_Mega_Rayquaza | - |  | 71.6 |   |  |  |   |  |
| Ogerpon_Mega_Kangaskhan | - |  | 52.6 |   |  |  |   |  |
| Mega_Kangaskhan_Crustle | - |  | 77.7 |   |  |  |   |  |

## Distillation decks (distill_worker --decks)

- `[0-9][0-9]_Slowking.txt` weight 0.400: real WR 46.0% vs bot 14.0% (+32.1 pts [+27.4, +37.0])
- `[0-9][0-9]_Alakazam_Dusknoir.txt` weight 0.319: real WR 54.5% vs bot 40.2% (+14.3 pts [+4.6, +24.5])
- `[0-9][0-9]_N_s_Zoroark.txt` weight 0.281: real WR 53.4% vs bot 40.8% (+12.6 pts [+5.9, +19.1])

## Exploiter targets (overrated by the net)

- `[0-9][0-9]_Crustle.txt`: overrated: bot 76.4% vs real WR 52.8% (-23.6 pts [-29.7, -17.1])
