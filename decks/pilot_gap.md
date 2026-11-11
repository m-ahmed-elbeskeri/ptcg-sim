# Pilot gap: decks/meta_check/vast_next_u3242

- net round robin: update 3242, 175,680 games; search: `search:py/python/train/runs/vast_next/day_snapshot.pt,mode=is,sims=32,leaves=4,batch=1024`
- real side: decks/limitless_online/meta.json (2026-11-07..2026-11-11, 2844 players, >= 60 matches); 2000 bootstrap samples, 95% intervals
- distill flag: search gain lower bound >= 0 and >= 8 pts, or reality gap >= 10 pts with lower bound > 0. Overrated (reality gap <= -10 pts, upper bound < 0) -> exploiter targets

| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |
|---|---|---|---|---|---|---|---|---|
| Dragapult | 7.9% | 50.6 | 60.4 | -9.9 [-12.9, -6.7] | 63.2 | 63.9 | +0.8 [-1.9, +3.4] |  |
| Basic_Box | 6.3% | 50.2 | 48.5 | +1.7 [-1.7, +5.2] | 49.0 | 47.6 | -1.4 [-4.5, +1.5] |  |
| Slowking | 5.0% | 45.0 | 14.4 | +30.6 [+27.0, +34.4] | 8.0 | 7.8 | -0.2 [-1.9, +1.4] | **distill** |
| Alakazam_Dudunsparce | 3.8% | 49.5 | 53.3 | -3.8 [-8.0, +0.3] | 59.2 | 59.7 | +0.6 [-2.2, +3.4] |  |
| Dhelmise | 3.0% | 47.2 | 56.1 | -8.9 [-13.9, -4.1] |  |  |   |  |
| N_s_Zoroark | 2.8% | 51.4 | 41.2 | +10.2 [+5.2, +15.1] | 46.6 | 49.0 | +2.4 [-0.4, +5.2] | **distill** |
| Dragapult_Dudunsparce | 2.8% | 53.0 | 58.6 | -5.6 [-10.6, -1.0] |  |  |   |  |
| Crustle | 2.4% | 51.8 | 77.7 | -25.9 [-31.2, -20.8] | 83.3 | 80.8 | -2.5 [-4.8, -0.3] | exploiter target |
| Festival_Lead | 1.9% | 50.5 | 47.6 | +3.0 [-2.8, +9.1] |  |  |   |  |
| Dragapult_Blaziken | 1.8% | 51.9 | 55.5 | -3.7 [-9.5, +2.4] | 56.8 | 57.9 | +1.1 [-1.7, +3.9] |  |
| Rocket_s_Honchkrow | 1.7% | 53.7 | 42.8 | +10.9 [+4.8, +17.4] | 44.8 | 44.1 | -0.7 [-3.5, +2.1] | **distill** |
| Dragapult_Dusknoir | 1.2% | 46.0 | 53.5 | -7.5 [-15.0, +0.0] | 54.5 | 54.6 | +0.1 [-2.8, +3.1] |  |
| Alakazam_Dusknoir | 1.2% | 52.9 | 40.9 | +12.0 [+4.6, +19.9] |  |  |   | **distill** |
| Raging_Bolt_Ogerpon | 0.7% | 44.2 | 45.8 | -1.5 [-11.8, +8.5] |  |  |   |  |
| Rocket_s_Mewtwo | 0.5% | 44.6 | 42.5 | +2.1 [-8.6, +13.3] |  |  |   |  |
| Hydrapple | - |  | 64.3 |   |  |  |   |  |
| Mega_Kangaskhan_Ogerpon | - |  | 58.9 |   |  |  |   |  |
| Mega_Kangaskhan_Mega_Rayquaza | - |  | 71.5 |   |  |  |   |  |
| Ogerpon_Mega_Kangaskhan | - |  | 53.2 |   |  |  |   |  |
| Mega_Kangaskhan_Crustle | - |  | 79.4 |   |  |  |   |  |

## Distillation decks (distill_worker --decks)

- `[0-9][0-9]_Slowking.txt` weight 0.400: real WR 45.0% vs bot 14.4% (+30.6 pts [+27.0, +34.4])
- `[0-9][0-9]_Alakazam_Dusknoir.txt` weight 0.217: real WR 52.9% vs bot 40.9% (+12.0 pts [+4.6, +19.9])
- `[0-9][0-9]_Rocket_s_Honchkrow.txt` weight 0.198: real WR 53.7% vs bot 42.8% (+10.9 pts [+4.8, +17.4])
- `[0-9][0-9]_N_s_Zoroark.txt` weight 0.185: real WR 51.4% vs bot 41.2% (+10.2 pts [+5.2, +15.1])

## Exploiter targets (overrated by the net)

- `[0-9][0-9]_Crustle.txt`: overrated: bot 77.7% vs real WR 51.8% (-25.9 pts [-31.2, -20.8])
