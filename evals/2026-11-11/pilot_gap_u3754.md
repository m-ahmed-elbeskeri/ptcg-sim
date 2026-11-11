# Pilot gap: evals/2026-11-11/mc_u3754

- net round robin: update 3754, 43,920 games; search: none
- real side: decks/limitless_online/meta.json (2026-11-05..2026-11-09, 1588 players, >= 60 matches); 2000 bootstrap samples, 95% intervals
- distill flag: search gain lower bound >= 0 and >= 8 pts, or reality gap >= 10 pts with lower bound > 0. Overrated (reality gap <= -10 pts, upper bound < 0) -> exploiter targets

| archetype | online share | real WR | bot WR | reality gap [95%] | net WR (search pairs) | search WR | search gain [95%] | flag |
|---|---|---|---|---|---|---|---|---|
| Dragapult | 7.6% | 51.0 | 56.8 | -5.9 [-9.9, -1.7] |  |  |   |  |
| Basic_Box | 6.9% | 52.2 | 45.6 | +6.6 [+2.6, +10.5] |  |  |   |  |
| Slowking | 5.2% | 46.0 | 14.9 | +31.1 [+26.0, +36.2] |  |  |   | **distill** |
| Alakazam_Dudunsparce | 4.5% | 48.4 | 54.7 | -6.3 [-11.8, -1.1] |  |  |   |  |
| Dhelmise | 3.7% | 47.5 | 54.7 | -7.1 [-13.2, -1.3] |  |  |   |  |
| Crustle | 2.9% | 52.8 | 73.0 | -20.2 [-26.8, -13.8] |  |  |   | exploiter target |
| Dragapult_Dudunsparce | 2.7% | 52.5 | 58.2 | -5.7 [-12.2, +0.8] |  |  |   |  |
| N_s_Zoroark | 2.6% | 53.4 | 43.8 | +9.6 [+2.4, +16.3] |  |  |   |  |
| Dragapult_Blaziken | 2.0% | 51.8 | 58.3 | -6.5 [-14.4, +1.0] |  |  |   |  |
| Festival_Lead | 2.0% | 51.7 | 49.4 | +2.3 [-5.2, +9.8] |  |  |   |  |
| Rocket_s_Honchkrow | 1.9% | 50.6 | 46.5 | +4.2 [-3.7, +12.6] |  |  |   |  |
| Alakazam_Dusknoir | 1.3% | 54.5 | 44.0 | +10.5 [+0.6, +20.1] |  |  |   | **distill** |
| Dragapult_Dusknoir | 1.1% | 51.0 | 51.8 | -0.8 [-10.6, +9.5] |  |  |   |  |
| Raging_Bolt_Ogerpon | 0.8% |  | 44.3 |   |  |  |   |  |
| Rocket_s_Mewtwo | 0.6% |  | 40.4 |   |  |  |   |  |
| Hydrapple | - |  | 63.2 |   |  |  |   |  |
| Mega_Kangaskhan_Ogerpon | - |  | 60.1 |   |  |  |   |  |
| Mega_Kangaskhan_Mega_Rayquaza | - |  | 73.9 |   |  |  |   |  |
| Ogerpon_Mega_Kangaskhan | - |  | 53.2 |   |  |  |   |  |
| Mega_Kangaskhan_Crustle | - |  | 75.1 |   |  |  |   |  |

## Distillation decks (distill_worker --decks)

- `[0-9][0-9]_Slowking.txt` weight 0.500: real WR 46.0% vs bot 14.9% (+31.1 pts [+26.0, +36.2])
- `[0-9][0-9]_Alakazam_Dusknoir.txt` weight 0.500: real WR 54.5% vs bot 44.0% (+10.5 pts [+0.6, +20.1])

## Exploiter targets (overrated by the net)

- `[0-9][0-9]_Crustle.txt`: overrated: bot 73.0% vs real WR 52.8% (-20.2 pts [-26.8, -13.8])
