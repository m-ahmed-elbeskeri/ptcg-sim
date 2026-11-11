# Pilot gap: decks/meta_check

- net round robin: update 1120, 75,264 games; search: `search:CKPT,mode=is,sims=32,leaves=4,batch=256`
- real side: decks/limitless_online/meta.json (2026-11-05..2026-11-09, 1588 players, >= 60 matches); 2000 bootstrap samples, 95% intervals
- distill flag: search gain lower bound >= 0 and >= 8 pts, or reality gap >= 10 pts with lower bound > 0. Overrated (reality gap <= -10 pts, upper bound < 0) -> exploiter targets

| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |
|---|---|---|---|---|---|---|---|---|
| Dragapult | 7.6% | 51.0 | 60.8 | -9.9 [-13.8, -5.8] | 58.3 | 60.5 | +2.2 [-2.7, +7.2] |  |
| Basic_Box | 6.9% | 52.2 | 50.4 | +1.8 [-2.4, +6.0] | 43.7 | 45.5 | +1.8 [-3.5, +7.1] |  |
| Slowking | 5.2% | 46.0 | 20.1 | +26.0 [+21.0, +30.7] |  |  |   | **distill** |
| Alakazam_Dudunsparce | 4.5% | 48.4 | 61.1 | -12.6 [-17.8, -7.7] | 61.2 | 54.4 | -6.8 [-11.8, -2.1] | exploiter target |
| Dhelmise | 3.7% | 47.5 | 54.3 | -6.8 [-12.8, -0.7] |  |  |   |  |
| Crustle | 2.9% | 52.8 | 76.7 | -23.9 [-30.5, -17.4] |  |  |   | exploiter target |
| Dragapult_Dudunsparce | 2.7% | 52.5 | 58.3 | -5.8 [-12.1, +1.1] |  |  |   |  |
| N_s_Zoroark | 2.6% | 53.4 | 36.3 | +17.1 [+10.3, +24.1] | 28.7 | 33.8 | +5.1 [+0.7, +9.6] | **distill** |
| Dragapult_Blaziken | 2.0% | 51.8 | 52.1 | -0.4 [-7.7, +7.1] | 48.5 | 45.3 | -3.2 [-8.0, +1.9] |  |
| Festival_Lead | 2.0% | 51.7 | 44.2 | +7.5 [+0.0, +15.4] |  |  |   |  |
| Rocket_s_Honchkrow | 1.9% | 50.6 | 20.3 | +30.3 [+22.6, +37.9] |  |  |   | **distill** |
| Alakazam_Dusknoir | 1.3% | 54.5 | 40.9 | +13.6 [+3.8, +22.8] |  |  |   | **distill** |
| Dragapult_Dusknoir | 1.1% | 51.0 | 55.7 | -4.7 [-14.4, +5.2] | 49.4 | 48.0 | -1.4 [-6.1, +3.3] |  |
| Raging_Bolt_Ogerpon | 0.8% |  | 52.3 |   |  |  |   |  |
| Rocket_s_Mewtwo | 0.6% |  | 42.2 |   |  |  |   |  |
| Hydrapple | - |  | 65.9 |   |  |  |   |  |

## Distillation decks (distill_worker --decks)

- `[0-9][0-9]_Rocket_s_Honchkrow.txt` weight 0.348: real WR 50.6% vs bot 20.3% (+30.3 pts [+22.6, +37.9])
- `[0-9][0-9]_Slowking.txt` weight 0.298: real WR 46.0% vs bot 20.1% (+26.0 pts [+21.0, +30.7])
- `[0-9][0-9]_N_s_Zoroark.txt` weight 0.197: real WR 53.4% vs bot 36.3% (+17.1 pts [+10.3, +24.1])
- `[0-9][0-9]_Alakazam_Dusknoir.txt` weight 0.157: real WR 54.5% vs bot 40.9% (+13.6 pts [+3.8, +22.8])

## Exploiter targets (overrated by the net)

- `[0-9][0-9]_Crustle.txt`: overrated: bot 76.7% vs real WR 52.8% (-23.9 pts [-30.5, -17.4])
- `[0-9][0-9]_Alakazam_Dudunsparce.txt`: overrated: bot 61.1% vs real WR 48.4% (-12.6 pts [-17.8, -7.7])
