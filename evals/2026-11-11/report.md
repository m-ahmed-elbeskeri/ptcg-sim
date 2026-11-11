# Local evaluation 2026-11-11: what should the next rented run do?

Laptop run (RTX 3050 Ti 4 GB, 16 threads, 8 GB RAM shared with another user's jobs: ~0.8 GB free and heavy paging
throughout, which slowed every job 2-5x but does not bias the results). Everything is reproducible from the scripts in
this folder; raw results are the `*.jsonl` files and `mc_u3754/`.

Checkpoints: **u2254** = `runs/vast_4090/best.pt` (= `play/ckpt/best.pt`), **u2291** = `runs/vast_4090/latest.pt`,
**u3651** = `runs/vast_next/best.pt`, **u3754** = `runs/vast_next/latest.pt`. **u3242 is not on this machine** (the
day's `day_snapshot.pt` was not synced; the league snapshots inside the checkpoints only reach back to u3640), so it is
skipped in Q1 and u3651 is the in-between point. For Q2 the synced u3242 meta-check results are used.

Intervals are 95%: Wilson for single win rates, bootstrap over paired deal seeds ("units", both seats of a seed
resampled together) for paired differences, parametric bootstrap for Elo.

## Summary

| Q | question | answer | key numbers |
|---|---|---|---|
| 1 | still improving? | **yes over the day; flat over its last ~100 updates** | u3754 +111 Elo [103, 119] over u2291 (wins 65.0% [63.3, 66.7]); u3754 vs u3651 51.0% [49.2, 52.7]; vs greedy:2 82% -> 91% |
| 2 | deck judgement u3242 -> u3754? | **no real change, same FAIL** | rho vs real online WR +0.02 -> +0.04 [-0.37, +0.51]; Slowking gap -32 -> -31 pp; Crustle +24 -> +20 pp; matchup matrices rho 0.98 |
| 3 | deeper search helps? | **gain at 128 sims, none at 32; Slowking's engine never found** | pooled gain s32 +3.1 [-2.1, +8.3], s128 +7.3 [+0.5, +16.1], s256 (2 decks) +9.9 [-2.1, +21.4]; Seek Inspiration used 0x at every depth (legal once in 192 net games) |
| 4 | built decks real improvements? | **no**: on the real meta field built #1 is not better than its seed | built - seed: u3754 net -6.1 [-11.3, -1.3]; u2291 net -0.7 [-5.7, +4.5]; search s64 +11 (n=78, inconclusive) |
| 5 | restarts / lam 0.98 help? | **no detectable effect** (laptop A/B, 60 updates each, very low power) | vs u3754 after 60 updates: base 46.8%, restarts 47.4%, lam 0.98 44.9%; rs - base +0.6 [-2.5, +3.6], lam - base -1.9 [-5.0, +1.1] pp; behaviour differences all inside noise |
| 6 | capacity check | **skipped** (no time / GPU left) | - |

## Q1. Is the bot still improving?

Round robin of the raw-policy pilots (Gumbel sampling at T = 1, like `arena.py`), both seats alternating, decks dealt
from the meta-weighted training pool (`py/python/train/configs/meta_weights.json`: 2194 lists -> 14578 dealing slots),
3072 games per pair. Fixed bots: 1024 games each. `h2h.py` -> `q1_h2h.jsonl`; `elo.py` -> `q1_tables.md`.

| checkpoint | Elo (u2291 = 0) | 95% CI | vs heuristic | vs greedy:2 |
|---|---|---|---|---|
| u2254 | -0 | [-10, +8] | 88.8% [86.7, 90.6] | 81.4% [78.9, 83.7] |
| u2291 | 0 | - | 85.3% [83.0, 87.3] | 82.3% [79.9, 84.5] |
| u3651 | +101 | [+92, +110] | 92.8% [91.0, 94.2] | 91.7% [89.8, 93.2] |
| u3754 | +111 | [+103, +119] | 93.0% [91.2, 94.4] | 91.2% [89.3, 92.8] |

| A | B | games | A win% | 95% CI |
|---|---|---|---|---|
| u2254 | u2291 | 3072 | 50.3 | [48.6, 52.1] |
| u2254 | u3651 | 3072 | 36.3 | [34.6, 38.0] |
| u2254 | u3754 | 3072 | 33.7 | [32.1, 35.4] |
| u2291 | u3651 | 3072 | 35.8 | [34.1, 37.5] |
| u2291 | u3754 | 3072 | 35.0 | [33.3, 36.7] |
| u3651 | u3754 | 3072 | 49.0 | [47.3, 50.8] |

- The vast_next day (u2291 -> u3754) is a real, large gain: ~ +110 Elo, u3754 wins 65% against the day's start;
  consistent with the fixed-bot gains (greedy:2 +9 pp). u2254 vs u2291 (37 updates apart) is a coin flip, as expected.
- The last ~100 updates (u3651 -> u3754) add +10 Elo [~0, +20]; the head-to-head CI just includes 50%. That is the
  cosine tail (LR ~1e-4) of the 5000-update schedule, so a flat end is expected and does not show saturation by
  itself. vast_next2's 7500-update schedule (LR back up to ~3.7e-4 at the resume point) is the right move.
- The fixed bots are saturated (91-93%) and do not separate u3651 from u3754. Keep them at vast_next2's 2% sanity share;
  use checkpoint head-to-heads (`h2h.py`, ~3 min per 3000-game pair even on this laptop) as the progress metric.

## Q2. Did deck judgement improve from u3242 to u3754?

`meta_check.py play` with u3754 on **exactly the same selection** as `decks/meta_check/vast_next_u3242` (verified:
identical `lists_net.json` lists and pairs; 20 archetypes incl. 4 JP, 60 lists, 1830 list pairs) with 12 units
(43,920 games; u3242 had 48), then `report` / `verdict` / `tools/pilot_gap.py`. Output: `mc_u3754/report.md`,
`pilot_gap_u3754.{json,md}`; `pilot_gap_u3242.{json,md}` is the same tool rerun on the synced u3242 results.

| criterion | u3242 | u3754 |
|---|---|---|
| rho vs real online match WR (13 archetypes) | +0.02 [-0.37, +0.51] | +0.04 [-0.37, +0.51] |
| rho vs top-8 share | +0.36 [+0.11, +0.59] | +0.34 [+0.08, +0.55] |
| cells outside 25-75% | 33.7% | 31.6% |
| max abs(bot - real) | 32.1 pp (Slowking) | 31.1 pp (Slowking) |
| mean abs(bot - real) over 13 archetypes (without Slowking) | 9.9 pp (8.1) | 9.0 pp (7.1) |
| verdict | FAIL | FAIL |

Per archetype (real online WR vs the net's online-share-weighted strength; u3754 gap intervals from pilot_gap):

| archetype | share | real WR | bot u3242 | bot u3754 | gap u3754 [95%] | change |
|---|---|---|---|---|---|---|
| Slowking | 5.2% | 46.0 | 14.0 | 14.9 | +31.1 [+26.0, +36.2] | none |
| Crustle | 2.9% | 52.8 | 76.4 | 73.0 | -20.2 [-26.8, -13.8] | slightly less overrated |
| Alakazam_Dusknoir | 1.3% | 54.5 | 40.2 | 44.0 | +10.5 [+0.6, +20.1] | better |
| N_s_Zoroark | 2.6% | 53.4 | 40.8 | 43.8 | +9.6 [+2.4, +16.3] | better (no longer flagged) |
| Rocket_s_Honchkrow | 1.9% | 50.6 | 43.6 | 46.5 | +4.2 [-3.7, +12.6] | better |
| Dhelmise | 3.7% | 47.5 | 55.3 | 54.7 | -7.1 [-13.2, -1.3] | none |
| Dragapult | 7.6% | 51.0 | 59.3 | 56.8 | -5.9 [-9.9, -1.7] | slightly better |
| Basic_Box | 6.9% | 52.2 | 47.3 | 45.6 | +6.6 [+2.6, +10.5] | slightly worse |
| Alakazam_Dudunsparce | 4.5% | 48.4 | 52.3 | 54.7 | -6.3 [-11.8, -1.1] | slightly worse |
| Dragapult_Blaziken | 2.0% | 51.8 | 54.8 | 58.3 | -6.5 [-14.4, +1.0] | slightly worse |
| Dragapult_Dudunsparce | 2.7% | 52.5 | 57.8 | 58.2 | -5.7 [-12.2, +0.8] | none |
| Festival_Lead | 2.0% | 51.7 | 47.6 | 49.4 | +2.3 [-5.2, +9.8] | none |
| Dragapult_Dusknoir | 1.1% | 51.0 | 52.7 | 51.8 | -0.8 [-10.6, +9.5] | none |

- The matchup matrix barely moved: Spearman 0.98 between the u3242 and u3754 matrices over 190 archetype cells, mean
  abs change 4.1 pp (about the sampling noise of 12 units). The one large move: Dragapult_Blaziken vs Crustle 13% -> 39%.
- So ~500 more updates of self-play made the pilot stronger in general (Q1) but did **not** change which decks it thinks
  are good. The two systematic errors stay: Slowking is unplayable for the net (15% vs 46% real) and Crustle is
  overrated (its opponents misplay against it).
- pilot_gap u3754: distill decks Slowking (0.50), Alakazam_Dusknoir (0.50); exploiter target Crustle (u3242: Slowking
  0.40, Alakazam_Dusknoir 0.32, N_s_Zoroark 0.28; Crustle). No search run for u3754 (Q3 covers search).

## Q3. Does deeper search help?

`sidepilot.py`: the candidate deck is piloted by ISMCTS (`mode=is`, u3754, leaves 4 at 32 sims and 8 at 128/256) or the
raw net; **the field is always the raw u3754 net**, so this isolates "does search play this deck better" (meta_check's
search run puts search on both seats). Field: Dragapult 583/01, Alakazam_Dudunsparce 584/09, Basic_Box 606/21. Paired
seeds: 8 units x 3 opponents x 2 seats = 48 games per deck and setting (net: 32 units; comparisons use the shared 8).
The candidate's decisions are scanned for Seek Inspiration / Rocket Feathers / Gemstone Mimicry. s256 ran for Slowking
and Honchkrow only (~7-14 min per deck here). Files: `q3_search.jsonl`, `q3_tables.md`, `q3_pooled.md`.

| deck | net (192 games) | s32 gain | s128 gain | s256 gain | Seek Inspiration used / legal per game |
|---|---|---|---|---|---|
| Slowking 584/01 | 6.2% [2.6, 9.9] | -4.2 [-10.4, 0.0] | +0.0 [-6.2, +6.2] | +7.3 [-2.1, +16.7] (17.7% abs.) | net 0.00/0.01; s32, s128, s256: 0/0 |
| Rocket_s_Honchkrow 584/02 | 40.1% [33.3, 46.9] | +8.3 [-4.2, +22.9] | **+16.7 [+2.1, +31.2]** | +12.5 [-10.4, +33.3] | (Rocket Feathers per game 2.93 / 2.79 / 2.50 / 2.69) |
| Dragapult 606/03 | 60.9% [54.2, 67.2] | +0.0 [-20.8, +18.8] | +6.2 [-8.3, +18.8] | - | |
| Hydrapple 584/22 | 54.7% [48.4, 60.9] | +8.3 [-10.4, +25.0] | +6.2 [-16.7, +25.0] | - | |
| **pooled** | | +3.1 [-2.1, +8.3] (4 decks) | **+7.3 [+0.5, +16.1]** (4 decks); +8.3 [0.0, +17.7] (Slowking+Honchkrow) | +9.9 [-2.1, +21.4] (Slowking+Honchkrow) | |

(gains in pp vs the net on the same deals; 8 seed units per cell, so per-deck intervals are wide.)

- 32 sims (what meta_check and the distillation smoke used) is no better than the raw net, matching the u3242 meta
  check (abs(search - net) <= 2.7 pp).
- 128 sims gives a measurable gain (+7 pp pooled, lower bound just above 0); 256 is not clearly better than 128 on the
  two decks where both ran (+9.9 vs +8.3). Cost per move here: s128 ~3-4x, s256 ~6-9x that of s32.
- **Slowking: no depth uses Seek Inspiration, because it is almost never legal**: in 192 raw-net games it was on offer
  once (it needs an Active Slowking with Psychic + Colorless attached). The failure is the multi-turn set-up (evolve
  Slowpoke, power it, stack the deck with Codebreaking / Academy at Night, bring it Active), not the attack choice. The
  s256 gain for Slowking (6% -> 18%) comes from its other attackers (Mega Kangaskhan ex, Kyurem, Latias), not the engine.
- So search distillation at **128 sims** is worth running as a general policy improver (Honchkrow +17 pp is the largest
  single gain); at 32 sims it is not. **It will not fix Slowking.**

## Q4. Are the built decks real improvements?

`sidepilot.py`, the same pilot on both seats. Candidates: built #1 `vast_next_u3242_final/01_Hydrapple_ex_Meganium.txt`,
its seed **Hydrapple 584/22** (the builder's "best built vs seeds" ancestor) and **Dragapult 606/11** (best human seed).
The field is the **real** online meta, not the builder's: one representative list (meta_check's first list) of each of
the 13 archetypes with >= 60 Limitless online matches, **including Crustle, Slowking and Rocket_s_Honchkrow** (which the
builder excluded), weighted by online entry share (`q4_field.json`, `q4_weights.json`). Net pilots: 40 units x 13
opponents x 2 seats = 1040 games per deck and pilot; search pilot (s64, leaves 8, both seats): 3 units = 78 games per
deck. Files: `q4_decks.jsonl`, `q4_paired.py`, `q4_tables.md`.

| pilot | built #1 Hydrapple ex/Meganium | seed Hydrapple 584/22 | Dragapult 606/11 |
|---|---|---|---|
| net u3754 (online-share wtd) | 60.7% [56.4, 64.5] | 66.8% [64.0, 69.5] | 57.5% [53.6, 61.2] |
| net u2291 (online-share wtd) | 64.2% [59.3, 68.5] | 64.8% [61.3, 68.4] | 61.6% [58.2, 65.0] |
| search s64 u3754 (raw, n=78 each) | 68.6% | 59.0% | 52.6% |

Paired differences (same opponents, deals and seats, online-share weighted):

| pilot | built - seed | built - Dragapult | seed - Dragapult |
|---|---|---|---|
| net u3754 | **-6.1 [-11.3, -1.3]** | +3.2 [-2.7, +9.6] | **+9.3 [+4.9, +14.0]** |
| net u2291 | -0.7 [-5.7, +4.5] | +2.5 [-3.1, +7.8] | +3.2 [-1.5, +8.2] |
| search s64 (78 games / 3 seeds each: roughly +-15 pp) | +11.4 | +19.5 | +8.1 |

- The builder reported built #1 at 59.4% vs its field and +5.7 [+-3.3] over the seed. Against the real meta field that
  improvement **does not hold**: 6 pp *worse* than the seed under the pilot it was built with (u3754), equal under
  u2291. Its edge was against the builder's own field: ~47% of that field's weight was elite Hydrapple ex / Meganium
  copies, plus 10 meta lists without Crustle / Slowking / Honchkrow.
- Per opponent (net u3754, built vs seed): it loses to Basic_Box (69 vs 86), Festival_Lead (54 vs 72), Honchkrow
  (51 vs 62), Alakazam_Dusknoir (53 vs 64), Alakazam_Dudunsparce (39 vs 49), Crustle (9 vs 18) and gains only vs
  Dragapult (51 vs 48) and Dragapult_Dudunsparce (60 vs 55): it was tuned to the Hydrapple/Dragapult-heavy builder field.
- The s64 search sample points the other way (+11) but is far too small (78 games, 3 deal seeds) to overturn a
  1040-game paired result: unresolved, needs >= 500 search games.
- Pilot dependence: the u2291 pilot ranks the three decks within ~3 pp of each other; u3754 separates the seed. The deck
  ranking is not stable across pilots, so a builder result needs a second pilot (and a real-meta field) before it is
  believed.
- All three decks score 90-100% vs Slowking and 4-21% vs Crustle: they inherit the net's Slowking / Crustle errors.

Odd list features (`vast_next_u3242_final/*.txt`):

- **#01 (the winner) has a 1-2-2 Meganium line** (1 Chikorita, 2 Bayleef, 2 Meganium): at most one Meganium unless the
  single Chikorita is recovered; every other Hydrapple build keeps 2-2-2.
- #01 cut **all 4 Forest of Vitality** (the seed's stadium that enables early evolution) plus Briar, Dawn, Judge and
  Lana's Aid, for +1 Boss's Orders, +2 Poké Pad, +1 Night Stretcher and 18 basic Grass Energy (seed: 13).
- #01's Energy is split across two pool entries, 6 "Basic Grass Energy" (sv2-278) + 12 "Grass Energy"
  (swsh12pt5-152): the pool has two distinct card ids for the same basic Energy. Harmless in play, but the builder
  treats them as different genes (worth merging in `tools/build_pool.py`).
- **#15 Dragapult ex / Dudunsparce runs 1 Dudunsparce with 0 Dunsparce** (a dead card) and a five-entry Energy split
  (1 Basic Fire + 3 Fire + 3 Darkness + 1 Basic Psychic + 3 Psychic). #02 runs 4 Budew.
- All Dragapult builds keep the standard 4-4-3 Dreepy line: the line thinning is Hydrapple-specific.

## Q5. Do the new training aids help? (laptop A/B)

Three arms continue u3754 with the same seed and **the same number of PPO updates** (60: u3754 -> u3814), differing
only in one setting: **base** (vast_next learner, lam 0.95, no restarts), **rs** (`restarts.prob=0.15`, other restart
settings default), **lam** (`ppo.lam=0.98`). Config `ab_laptop.yaml` (no exploiters / deck rules / evals; league self
0.5, snapshots 0.3 with u3754's 12 snapshots, fixed bots 0.2), driver `run_q5c.sh`, evaluation `q5_eval.py`
(2048 games vs u3754 on the meta-weighted pool, both seats; behaviour.py's three pilot-audit matchups with 128 games
each), tables `q5_tables.md`, `q5_train_stats.txt`.

How small this is: 64 envs x 32 steps = 2048 samples per update, **~123k samples per arm, about one update of the
rented run** (4096 envs x 32 = 131k). The plan was 30-40 min of wall time at 256 envs; at 256 envs the trainer
committed > 7 GB and thrashed on this shared 8 GB laptop (4 updates in 6 min, `q5_probe.log` is the 64-env probe), so
the arms run 64 envs and a fixed update count (~10-11 min each; equal updates is also fairer than equal wall time
on a machine whose speed varied 3x with the other user's load). Also: the `py/ptcg_py.pyd` in the main checkout is a
**Nov 9 build without `VecEnv.cell_features` / `snapshot` / `restore`**, so the first restarts arm crashed
(`q5_failed_first_try/`). All three arms were rerun with the build of commit 41b3b64 (identical `py/src` + `src` to main
HEAD) from `.claude/worktrees/agent-ac4ea8d48e061e883/py/ptcg_py.pyd`, copied in for the run; the original file was put
back afterwards. **Rebuild `py/ptcg_py.pyd` on the laptop before using restarts locally.**

| metric (after 60 updates) | u3754 (start) | base | rs (restarts 0.15) | lam 0.98 |
|---|---|---|---|---|
| win% vs u3754 (2048 games) | 50 (ref) | 46.8 [44.7, 49.0] | 47.4 [45.2, 49.6] | 44.9 [42.8, 47.1] |
| Crustle win (vs Dragapult, 128 g) | 0.69 | 0.70 | 0.77 | 0.71 |
| crustle_ex_attacks_wasted (should fall) | 0.30 | 0.56 | 0.51 | 0.44 |
| Slowking win | 0.06 | 0.08 | 0.04 | 0.09 |
| slowking_seek_per_game (offered) | 0.000 (0.000) | 0.008 (0.008) | 0.000 (0.000) | 0.008 (0.023) |
| Honchkrow win | 0.17 | 0.13 | 0.20 | 0.16 |
| honchkrow_rf_ex_short (should fall) | 0.36 | 0.39 | 0.31 | 0.36 |
| sps / value loss / explained var / KL (training means) | | 209 / 0.411 / 0.896 / 0.012 | 200 / 0.418 / 0.896 / 0.016 | 192 / 0.406 / 0.863 / 0.013 |
| restart fraction of new games (end) | | 0 | 0.15 (archive 1660 entries, 1509 cells) | 0 |

Differences vs base (normal approximation, 95%):

| arm - base | win% vs u3754 | Slowking win | Honchkrow win | Crustle win |
|---|---|---|---|---|
| rs | +0.6 [-2.5, +3.6] | -3.9 [-9.6, +1.8] | +7.8 [-1.2, +16.8] | +6.2 [-4.5, +17.0] |
| lam | -1.9 [-5.0, +1.1] | +1.6 [-5.3, +8.4] | +3.9 [-4.7, +12.5] | +0.8 [-10.4, +11.9] |

- **No detectable effect of either aid** at this scale: both differences in general strength are within +-3 pp, and
  every behaviour difference is inside its noise (128 games per matchup gives +-10-17 pp intervals on win rates;
  indicator values like crustle_ex_attacks_wasted move by 0.1-0.25 between arms *and* between u3754 and base, i.e. noise).
- All three arms end slightly **weaker** than u3754 (base -3.2 [-5.3, -1.0] pp): 60 small-batch updates (minibatch
  256, 2048 samples, no exploiters) at the schedule's LR add noise rather than signal. This is a property of the
  laptop setup, not of the aids.
- What the A/B does show: restarts work mechanically on main's code (15% of new games restored, ~1.5k cells after
  60 updates, KL a bit higher 0.016 vs 0.012, sps -4%); lam 0.98 trains stably (value loss unchanged, explained variance
  0.86 vs 0.90, as expected from the longer horizon). Neither broke anything; neither is shown to help.
- An effect of the size that would matter (a few Elo per 100 updates, or Slowking's Seek rate rising from 0) needs the
  rented box: run the arms as 2 x ~150-update branches from the same checkpoint there and compare with `h2h.py`.

## Q6. Capacity check

Skipped: the GPU was busy with Q1-Q5 for the whole budget, and with ~0.8 GB of free RAM a 16M distillation run would
mostly have measured paging. Indirect evidence only: the head-to-head is flat over u3651 -> u3754 at LR ~1e-4 (Q1),
which is what a schedule tail looks like, not proof of underfitting; and the two systematic errors (Slowking, Crustle)
are exploration / opponent-modelling problems a bigger net would not obviously fix. Run this check on the rented box
(minutes there) before paying for a bigger net.

## Recommendation for the next rented run

Run **vast_next2 as planned (resume u3754, 7500-update schedule)** with these changes:

| setting | recommendation | why (this report) |
|---|---|---|
| training length / LR | keep 7500 updates (LR back up from the cosine tail) | Q1: +111 Elo over the day, flat only in the LR tail |
| fixed bots | keep at 2% total (0.5% each) | Q1: saturated at 91-93%, no longer informative |
| progress metric | add a checkpoint head-to-head (`evals/2026-11-11/h2h.py`, prev day vs new, 3000 games) to the day summary | Q1: it resolves +10 Elo; the bot evals do not |
| exploiters | keep ONE rotating exploiter; weight the rotation toward **crustle** (Crustle is still +20 pp overrated, its opponents misplay it) | Q2 |
| search distillation | **enable, at sims 128** (as day.sh now does), weight 0.1 / value 0.05; never at 32 | Q3: s32 gain +3.1 [-2.1, +8.3]; s128 +7.3 [+0.5, +16.1]; s256 not clearly better than s128 at 2x the cost |
| distillation decks | **not** pilot_gap's reality-gap list as is: spend it on decks with a measured search gain (Rocket_s_Honchkrow +17 pp at s128) plus the meta-weighted deal; drop Slowking from the distill decks | Q3: search never finds Slowking's engine (Seek Inspiration legal once in 192 games), so distilling Slowking games teaches nothing about it |
| Slowking | treat as a separate problem: restarts seeded from / weighted toward positions where Seek Inspiration is legal, or a short BC phase on scripted/human Slowking lines; until then exclude Slowking from the meta-check pass bar's max-gap criterion and from builder fields | Q2/Q3: gap -31 pp unchanged by 500 updates and by search |
| restarts (prob 0.15) | **optional, off by default**; if on, run it as a branch, not the main line (e.g. a 150-update branch vs the main line, compared with h2h.py) | Q5: no effect detectable (+0.6 [-2.5, +3.6] pp), mechanics OK |
| lam 0.98 | keep vast_next2's 0.98 only if you want it for the Slowking-type set-up credit; the laptop shows no gain (-1.9 [-5.0, +1.1] pp) and no harm; a lam_schedule ramp 0.95 -> 0.98 over ~500 updates is the lower-risk choice | Q5 |
| bigger net | **not yet**; run the capacity check first on the box (value-outcome fit on held-out self-play, ~10 min), see Q6 | Q6 skipped; no evidence of underfitting |
| deck builder | **do not run it as is**. If run: (1) field = real online meta incl. Crustle / Slowking / Honchkrow (one list per archetype, online-share weights), elites capped at <= 25% of the field weight; (2) final ranking against that real field with **two pilots** (current + previous day's checkpoint), report the paired built-vs-seed difference; (3) search verification at **s128 with >= 512 games** per finalist; (4) list sanity rules: no evolution card without its pre-evolution, Stage 2 lines no thinner than 2-x-x unless Rare Candy, merge duplicate basic Energy ids | Q4: the reported +5.7 pp over the seed is -6.1 [-11.3, -1.3] on the real field under the same pilot, -0.7 under u2291 |
| meta check | keep it; add a search run at **s128** (not s32) on 6 archetypes incl. Honchkrow / Zoroark | Q2/Q3 |
| local bindings | rebuild `py/ptcg_py.pyd` on the laptop (the main checkout's is a Nov 9 build without restarts support) | Q5 |

## What remains uncertain

- **Q3 is low power**: 48 games per deck and setting (8 deal seeds); per-deck intervals are +-15-25 pp and only the
  pooled s128 gain clears zero (barely). Whether s256 beats s128 is unknown. Dragapult / Hydrapple were not run at s256.
  The field side was the raw net only; a search-vs-search setup (meta_check style) can give different numbers.
- **Q4 search check is inconclusive**: 78 games per deck at s64 point the other way (+11 built vs seed). The net-pilot
  result (1040 paired games) is solid for the *net* pilot; whether the built list is better for a stronger player is
  not settled. The field is one list per archetype; other lists may change the ranking. All decks inherit the net's
  Slowking (90-100% wins) and Crustle (4-21%) errors.
- **Q5 says nothing about the aids' long-run value**: ~123k samples per arm (about one rented-box update), 64 envs,
  no exploiters, evaluated with 128-game behaviour samples. Only effects > ~3 pp in general strength would have shown.
- **Q2**: u3754 used 12 units vs 48 for u3242, so per-cell noise is ~2x larger (the archetype-level numbers are still
  tight). u3242 itself could not be replayed (checkpoint not on this machine).
- **Q1**: Elo assumes transitivity; the pool is meta-weighted, so the ratings mean "on the training deal", not on any
  specific deck. Seat balance was fine (seat 0 / seat 1 within 3 pp everywhere).
- Q6 (capacity) is open. The proposed policy-imitation comparison is also weak by design: the current net reproduces its
  own policy exactly, so a 16M student can only match it; a held-out **value / outcome** fit (or imitation of s128
  search targets) is the test that can show underfitting.
- The laptop was heavily paging during all runs (another user's processes); this only affected speed, but it is why
  some planned sizes were cut (s256 for 2 decks, Q5 at 64 envs).
