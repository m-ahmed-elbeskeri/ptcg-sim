# Pilot gap: decks/meta_check/vast_next2_u5047

- net round robin: update 5047, 175,680 games; search: `search:py/python/train/runs/vast_next2/day_snapshot.pt,mode=is,sims=128,leaves=4,batch=1024`
- real side: decks/limitless_online/meta.json (2026-11-07..2026-11-11, 2844 players, >= 60 matches); 2000 bootstrap samples, 95% intervals
- distill flag: search gain lower bound >= 0 and >= 8 pts, or reality gap >= 10 pts with lower bound > 0. Overrated (reality gap <= -10 pts, upper bound < 0) -> exploiter targets

| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |
|---|---|---|---|---|---|---|---|---|
| Dragapult | 7.9% | 50.6 | 58.7 | -8.1 [-11.1, -5.1] | 62.9 | 62.8 | -0.1 [-5.3, +5.1] |  |
| Basic_Box | 6.3% | 50.2 | 49.7 | +0.5 [-2.9, +4.2] | 48.1 | 43.0 | -5.1 [-10.4, +0.1] |  |
| Slowking | 5.0% | 45.0 | 15.1 | +29.9 [+26.2, +33.9] | 9.8 | 7.6 | -2.2 [-5.2, +1.2] | **distill** |
| Alakazam_Dudunsparce | 3.8% | 49.5 | 51.5 | -2.0 [-6.1, +2.0] | 58.1 | 59.5 | +1.4 [-3.8, +6.5] |  |
| Dhelmise | 3.0% | 47.2 | 57.9 | -10.7 [-15.7, -5.8] |  |  |   | exploiter target |
| N_s_Zoroark | 2.8% | 51.4 | 41.6 | +9.8 [+4.6, +14.7] | 47.0 | 52.0 | +4.9 [-0.7, +10.7] |  |
| Dragapult_Dudunsparce | 2.8% | 53.0 | 58.8 | -5.9 [-10.7, -1.3] |  |  |   |  |
| Crustle | 2.4% | 51.8 | 74.7 | -22.9 [-28.2, -17.7] | 80.7 | 74.1 | -6.6 [-11.3, -1.9] | exploiter target |
| Festival_Lead | 1.9% | 50.5 | 46.6 | +3.9 [-1.9, +9.9] |  |  |   |  |
| Dragapult_Blaziken | 1.8% | 51.9 | 58.6 | -6.7 [-12.6, -0.6] | 59.7 | 65.8 | +6.1 [+0.5, +11.8] |  |
| Rocket_s_Honchkrow | 1.7% | 53.7 | 43.5 | +10.2 [+3.8, +16.6] | 46.5 | 57.4 | +10.9 [+5.9, +15.5] | **distill** |
| Dragapult_Dusknoir | 1.2% | 46.0 | 53.4 | -7.5 [-14.9, +0.1] | 54.1 | 58.0 | +4.0 [-1.3, +9.1] |  |
| Alakazam_Dusknoir | 1.2% | 52.9 | 43.2 | +9.7 [+2.4, +17.6] |  |  |   |  |
| Raging_Bolt_Ogerpon | 0.7% | 44.2 | 47.7 | -3.4 [-13.6, +6.4] |  |  |   |  |
| Rocket_s_Mewtwo | 0.5% | 44.6 | 43.5 | +1.1 [-9.7, +12.1] |  |  |   |  |
| Hydrapple | - |  | 66.2 |   |  |  |   |  |
| Mega_Kangaskhan_Ogerpon | - |  | 60.9 |   |  |  |   |  |
| Mega_Kangaskhan_Mega_Rayquaza | - |  | 72.0 |   |  |  |   |  |
| Ogerpon_Mega_Kangaskhan | - |  | 53.3 |   |  |  |   |  |
| Mega_Kangaskhan_Crustle | - |  | 75.4 |   |  |  |   |  |

## Distillation decks (distill_worker --decks)

- `[0-9][0-9]_Slowking.txt` weight 0.500: real WR 45.0% vs bot 15.1% (+29.9 pts [+26.2, +33.9])
- `[0-9][0-9]_Rocket_s_Honchkrow.txt` weight 0.500: search +10.9 pts [+5.9, +15.5] over the net; real WR 53.7% vs bot 43.5% (+10.2 pts [+3.8, +16.6])

## Exploiter targets (overrated by the net)

- `[0-9][0-9]_Crustle.txt`: overrated: bot 74.7% vs real WR 51.8% (-22.9 pts [-28.2, -17.7])
- `[0-9][0-9]_Dhelmise.txt`: overrated: bot 57.9% vs real WR 47.2% (-10.7 pts [-15.7, -5.8])
