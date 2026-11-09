# Meta check: does the bot's judgement of decks match real tournament results?

This is check 2, run before the network is used to pilot the deck builder. The question is simple: when the
trained network pilots both seats, does its ranking of the real meta archetypes agree with how those archetypes
actually did on Limitless?

- **Checkpoint:** `py/python/train/runs/vast_4090/latest.pt`, **update 1120**. I copied it to a scratch file on
  9 Nov 2026 at 09:56, after the sync finished, so later syncs could not change it during the run.
- **Script:** `py/python/deckbuild/meta_check.py`, with phases `real`, `select`, `play` and `report`.
- **Outputs in this folder:**
  - `real_metrics.csv`
  - `matchups_net.csv` (16x16 archetype matrix) and `matchups_search.csv`
  - `games_*.npz` (every game result)
  - `lists_*.json` (lists, pairs, checkpoint)
  - `analysis.json`

```bash
python -I py/python/deckbuild/meta_check.py play --ckpt CKPT --tag net --top 16 --lists 3 --units 32
python -I py/python/deckbuild/meta_check.py play --ckpt CKPT --tag search --top 6 --lists 2 --cross-only --units 48 \
    --minutes 45 --envs 128 --pilot "search:CKPT,mode=is,sims=32,leaves=4,batch=256"
python -I py/python/deckbuild/meta_check.py report --tags net search --boot 2000
```

## 1. Real performance (Limitless)

**Data.** `decks/limitless/` holds 50 tournaments, but 24 of them use a different card pool: Gholdengo Lunatone,
Mega Absol Box, Gardevoir Jellicent and so on, and none of their lists convert to `decks/real/`. I used only the
**26 tournaments the simulator plays**, meaning those where at least half the lists converted. That gives
**1,368 published lists**.

Limitless publishes only the top cut (top 64, 32 or about 25 lists). So every metric compares an archetype with
the other published lists in the same event:

| Metric | Definition |
|---|---|
| `share` | lists of the archetype / all published lists |
| `top8_share` | the archetype's top-8 finishes / all top-8 finishes (208 slots) |
| **`conversion`** | `top8_share / share`. A value of 1.0 means it reaches the top 8 exactly as often as its presence in the cut predicts. |
| `conversion16` | the same, using top 16 |
| `pct` | mean placing percentile inside the published cut, `(rank - 0.5) / n_published` (0 = 1st) |
| `exp_top8`, `p_top8` | expected top-8 finishes from presence alone (the sum, over the archetype's lists, of each event's top-8 fraction), and a two-sided Poisson p-value for the observed count |

**How reliable each metric is.** I split the 26 tournaments into two random halves and computed the Spearman rank
correlation of each metric over the 16 archetypes between the two halves. I repeated this over 500 splits, then
scaled the result up to the full data set with the Spearman-Brown formula:

| Metric | Split-half rho | Full-data reliability |
|---|---|---|
| share | +0.77 | **+0.87** |
| top8_share | +0.60 | **+0.75** |
| conversion (top 8) | +0.04 | +0.09 |
| conversion (top 16) | -0.01 | -0.02 |
| mean pct | -0.10 | -0.23 |

**Within the top cut, archetype performance is almost pure noise at this sample size.** Conversion and placing
percentile do not even agree with themselves across two halves of the data. Only two archetypes deviate
significantly from what their presence predicts:

- **N's Zoroark:** 3 top-8s against 13.0 expected (p = 0.002).
- **Festival Lead:** 2 top-8s against 7.7 expected (p = 0.03).

Every other archetype has p > 0.18.

The real metrics that carry signal are `share` and `top8_share`. Both mix popularity with success: players bring
strong decks, and strong decks make the cut. The real ranking is therefore weak by construction. No pilot could
reach a correlation with conversion much above sqrt(0.09), about 0.3.

## 2. Bot round-robin (network pilot)

**Setup**

- **Field:** the 16 most-played archetypes, each with at least 19 lists (the top 16 by list count).
- **Lists:** 3 per archetype, 48 lists in total. For each archetype I took the best-placing lists in the cut,
  with distinct card lists and from different events where possible.
- **Pairings:** every list against every list, including mirrors and self-pairs, for 1,176 list pairs.
- **Games per pair:** 32 paired seeds x both seats = 64 games. Unit k uses the same deal seed for every pair.
- **Pilot:** the raw policy with Gumbel sampling (the `arena.py` path the builder uses), 384 envs.

**Volume and precision**

- **75,264 games** in total, at about 30-50 games/s.
- One CUDA "unknown error" crash happened at unit 23 (a driver hiccup while another GPU app was running). The run
  resumed from the results saved after each unit.
- Each archetype-vs-archetype cell pools 9 list pairs, or 576 games: **±4.1% (95%)**.
- Each archetype's strength rests on 9,216 games.

**Sanity checks**

- **Seats:** seat 0 wins 51.1% overall. In exact self-mirrors (same list in both seats, 3,072 games) seat 0 wins
  **51.9%** (±1.8%). That is a small first-player edge, as expected.
- **Draws:** 0.16%.
- **List-vs-list mirrors:** same-archetype pairs average 48.9% over 48 pairs of 64 games.
  - 6 of the 48 fall outside ±12.5 pp, where noise alone would give about 2.4.
  - That fits small real differences between lists (for example Hydrapple 582/03 > 544/01).
  - There is no seat or ordering bias.

**Bot strength** is the win rate against the field, in two versions: weighted by real meta share (renormalised over
the 16, with the mirror counted as 50%), and unweighted. The 95% interval on each rank comes from resampling the
games.

| Bot rank | Archetype | Bot win% (meta-wtd) | Bot win% (unwtd) | Bot rank 95% CI | Lists | Share | Top-8 | Top-8 share | Conversion (top-8) | Conversion (top-16) | Mean pct | Wins | Real rank by share / top-8 share / conversion |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | Crustle | 81.2 | 75.5 | 1-1 | 44 | 3.2% | 10 | 4.8% | 1.50 | 0.83 | 0.498 | 0 | 12 / 6 / 1 |
| 2 | Hydrapple | 63.0 | 66.5 | 2-2 | 50 | 3.6% | 5 | 2.4% | 0.66 | 1.12 | 0.449 | 1 | 11 / 10 / 14 |
| 3 | Dragapult | 59.8 | 64.3 | 3-4 | 338 | 24.7% | 50 | 24.1% | 0.98 | 0.97 | 0.475 | 7 | 1 / 1 / 10 |
| 4 | Alakazam Dudunsparce | 57.8 | 59.2 | 3-4 | 66 | 4.8% | 9 | 4.3% | 0.90 | 0.95 | 0.490 | 2 | 5 / 8 / 12 |
| 5 | Dragapult Dudunsparce | 54.8 | 61.3 | 5-6 | 62 | 4.5% | 9 | 4.3% | 0.96 | 0.96 | 0.486 | 2 | 7 / 8 / 11 |
| 6 | Dragapult Dusknoir | 53.8 | 58.3 | 5-7 | 102 | 7.5% | 18 | 8.7% | 1.17 | 1.04 | 0.496 | 1 | 2 / 2 / 6 |
| 7 | Dhelmise | 52.3 | 54.9 | 6-7 | 20 | 1.5% | 4 | 1.9% | 1.32 | 0.83 | 0.512 | 0 | 15 / 12 / 4 |
| 8 | Dragapult Blaziken | 48.6 | 55.1 | 8-10 | 64 | 4.7% | 14 | 6.8% | 1.45 | 1.14 | 0.476 | 1 | 6 / 3 / 2 |
| 9 | Basic Box | 47.7 | 49.3 | 8-10 | 93 | 6.8% | 11 | 5.3% | 0.78 | 1.07 | 0.489 | 3 | 3 / 5 / 13 |
| 10 | Raging Bolt Ogerpon | 47.5 | 52.2 | 8-10 | 56 | 4.1% | 10 | 4.8% | 1.18 | 1.00 | 0.496 | 0 | 9 / 6 / 5 |
| 11 | Festival Lead | 36.4 | 45.7 | 11-12 | 54 | 4.0% | 2 | 1.0% | 0.24 | 0.49 | 0.570 | 0 | 10 / 16 / 15 |
| 12 | Alakazam Dusknoir | 35.0 | 39.2 | 11-13 | 19 | 1.4% | 3 | 1.5% | 1.04 | 0.87 | 0.430 | 1 | 16 / 14 / 9 |
| 13 | Rocket's Mewtwo | 34.5 | 43.6 | 12-13 | 24 | 1.8% | 4 | 1.9% | 1.10 | 1.38 | 0.493 | 0 | 14 / 12 / 8 |
| 14 | N's Zoroark | 28.7 | 34.2 | 14-14 | 88 | 6.4% | 3 | 1.5% | 0.23 | 0.79 | 0.595 | 0 | 4 / 14 / 16 |
| 15 | Slowking | 16.1 | 20.5 | 15-16 | 60 | 4.4% | 13 | 6.3% | 1.43 | 1.32 | 0.498 | 1 | 8 / 4 / 3 |
| 16 | Rocket's Honchkrow | 14.8 | 20.2 | 15-16 | 24 | 1.8% | 4 | 1.9% | 1.10 | 1.24 | 0.535 | 0 | 14 / 12 / 8 |

The bot's own ranking is tight: game resampling barely moves the ranks. Its precision is fine. The problems are a
noisy real side and a few decks where the bot is biased.

### Rank agreement

The table gives Spearman rho between bot strength and each real metric over the 16 archetypes. The 95% CIs come
from a joint bootstrap with 2,000 repetitions: tournaments are resampled for the real side, and games are resampled
per list pair for the bot side. These are percentile intervals. Because the real metrics are so noisy, the
intervals are skewed and not centred on the point estimate.

| Real metric | rho (meta-weighted) [95% CI] | rho (unweighted) [95% CI] | Metric reliability (split-half / full) |
|---|---|---|---|
| share | +0.26 [+0.10, +0.42] | +0.27 [+0.10, +0.44] | +0.77 / +0.87 |
| **top8_share** | **+0.42 [+0.14, +0.62]** | +0.45 [+0.15, +0.63] | +0.60 / +0.75 |
| conversion (top 8) | +0.04 [-0.26, +0.49] | +0.07 [-0.25, +0.51] | +0.04 / +0.09 |
| conversion (top 16) | -0.26 [-0.47, +0.26] | -0.20 [-0.44, +0.26] | -0.01 / -0.02 |
| -mean pct | +0.42 [-0.14, +0.67] | +0.42 [-0.15, +0.65] | -0.10 / -0.23 |

What the correlations say:

- **Agreement with the reliable metrics is weak and positive:** rho is +0.26 against share and +0.42 against top-8
  share. Both intervals exclude 0, but both sit far below what the metrics could support (reliability 0.87 and
  0.75).
- **Agreement with conversion is about 0.** Conversion is itself almost pure noise (reliability 0.09), so this
  neither supports nor refutes the bot.
- **A few outliers do most of the damage.** Dropping Slowking and Rocket's Honchkrow lifts rho against top-8 share
  to +0.54. Dropping Crustle as well gives +0.57. The bot's ordering of the "normal" ex decks is roughly right.
- **Where the real data has signal, the bot agrees.** It puts both significant under-performers in its bottom
  half: N's Zoroark at #14 and Festival Lead at #11. Both rank below every Dragapult variant, Basic Box and
  Raging Bolt.

### Matchup highlights

These come from `matchups_net.csv`: the row's win rate against the column, 576 games per cell.

- **Crustle (anti-ex wall)** beats every ex deck:
  - 86% vs Dragapult and 87% vs Dragapult Dusknoir
  - 91% vs Basic Box, 92% vs Hydrapple and 96% vs N's Zoroark
  - It is only roughly even with Alakazam Dudunsparce (46%) and Festival Lead (46%).
- **Slowking** loses every matchup except Rocket's Honchkrow (64%). It wins 11% vs Dragapult and 5% vs Alakazam
  Dudunsparce.
- **Rocket's Honchkrow** wins only 4-5% against every Dragapult variant.
- **Within the Dragapult family**, plain Dragapult beats every variant: 57% vs Dusknoir, 63% vs Dudunsparce and 66%
  vs Blaziken. This is plausible: it is the most-played list and the most frequent winner (7 of 26 events).
- **Alakazam Dudunsparce** beats Basic Box 75% and N's Zoroark 79%, but loses to Rocket's Mewtwo (31%) and
  Dhelmise (35%).
- **Hydrapple** beats N's Zoroark 92%, Basic Box 79% and Raging Bolt 77%, but wins only 8% vs Crustle.
- **Matchups are very lopsided overall:**
  - 40 of the 120 archetype pairs fall outside 20-80%.
  - 61 of 120 fall outside 30-70%.
  - Real matchups between top-cut decks rarely go beyond 30/70.

## 3. Disagreements

**Over-rated by the bot**

1. **Crustle: bot #1, winning 81% against the field.**
   - **Real record:** 3.2% share, 10 top-8s against 6.1 expected (not significant), and **0 wins in 26 events**.
     Under the bot's matrix it would win most events.
   - **How the engine handles it:** Mysterious Rock Inn is implemented as "prevent damage from attacks by the
     opponent's Pokémon ex" (`PassiveImmune {ex}`, checked in `Game::dmg_shielded`). It blocks damage only, so
     damage counters (Phantom Dive's 6 counters, Munkidori) still work, which matches the real rules.
   - **Likely reason: pilot skill against a wall.** Beating Crustle means switching to non-ex attackers or
     counter placement and Boss-ing around the wall. That is a multi-turn plan the sampled raw policy does not
     find: ex decks lose 85-96%.
   - **Likely contributor: training imbalance.** Crustle is about 3% of the decks the trainer deals, so the
     ex-deck side has seldom had to solve it.
   - **Next step:** inspect game logs before trusting this result (for example, how often Dragapult puts its
     counters on Crustle).
2. **Hydrapple: bot #2, winning 63%.**
   - **Real record:** conversion 0.66, 1 win, ranked 10-14 on the real metrics (not significant).
   - **Possible reasons:** the bot pilots this slow Grass engine better than opponents play around it, or the
     opponents fail to punish its setup turns.

**Under-rated by the bot**

3. **Slowking: bot #15, winning 16%.**
   - **Real record:** 4.4% share, **13 top-8s against 9.0 expected** (#4 by top-8 share), 1 win.
   - **The bot is clearly wrong here.** A deck that wins 16% of its games cannot make top 8s at this rate.
   - **Pilot skill:** Slowking has the hardest plan in this meta to execute. Seek Inspiration uses the attack of a
     milled top card, and the deck sets that card up with Ciphermaniac's Codebreaking and Secret Box. That needs
     stack-then-attack sequencing, which a sampled raw policy rarely chains together.
   - **Simulator fidelity:** `CopyAttack from MillTop` is implemented, but it is complex and should get a unit test
     against real rulings.
4. **Rocket's Honchkrow: bot #16, winning 15%.**
   - **Real record:** top-8s as expected (4 against 3.7).
   - **Pilot skill:** Rocket Feathers scales with the Team Rocket Supporters discarded from hand. That requires
     hand management across turns.
   - **Small sample:** 24 lists, so the real side is thin too.
5. **Dragapult Blaziken: bot #8 (48.6%).**
   - **Real record:** top-8 share 6.8% (rank 3) and conversion 1.45 (not significant).
   - The gap is mild. The deck depends on Blaziken's energy-acceleration lines.

**Where the bot agrees with reality:** N's Zoroark and Festival Lead, the only two significant real
under-performers, and plain Dragapult (most played, most wins), which the bot rates #3 overall and best of the ex
decks.

**The main issue is systematic, not one deck.**

- The bot's strengths range from 15% to 81%.
- The real top-cut data is consistent with nearly all 16 archetypes performing within a few points of each other,
  with only two significant deviations.
- Half of the bot's matchup cells are beyond 30/70.
- So the network pilot exaggerates the differences between decks: it plays some decks far better than others,
  and some far better against than with.
- For the builder, this means a search piloted by this net would favour "decks the net plays well" and "decks the
  net cannot play against" (Crustle-style walls), not "strong decks".

## 4. Search pilot (ISMCTS) on the top 6 archetypes

**Setup**

- **Pilot:** `search:CKPT,mode=is,sims=32,leaves=4,batch=256`.
- **Field:** the 6 most-played archetypes (Dragapult, Dragapult Dusknoir, Basic Box, N's Zoroark, Alakazam
  Dudunsparce, Dragapult Blaziken), 2 lists each.
- **Pairings:** cross-archetype pairs only (mirrors are 50% when pooled), 60 list pairs.
- **Volume:** 18 paired units x both seats = **2,160 games** in 45 minutes (0.8 games/s, about 50x slower than the
  raw net). That is 144 games per cell (±8%) and 720 games per archetype strength (±3.6%).
- **Seat balance:** seat 0 wins 49.6%.

| Archetype | Search win% (meta-wtd) | Net win%, same list pairs | Real top-8 share | Real conversion |
|---|---|---|---|---|
| Dragapult | 57.5 | 56.0 | 24.1% | 0.98 |
| Basic Box | 48.8 | 47.2 | 5.3% | 0.78 |
| Alakazam Dudunsparce | 48.5 | 56.2 | 4.3% | 0.90 |
| Dragapult Dusknoir | 46.3 | 49.3 | 8.7% | 1.17 |
| Dragapult Blaziken | 43.3 | 46.8 | 6.8% | 1.45 |
| N's Zoroark | 32.8 | 28.4 | 1.5% | 0.23 |

**Results**

- **The rankings barely move.**
  - Spearman between the search and net strengths on the same pairs is +0.71.
  - Cells differ by 5.0 pp on average, which is about the noise level.
  - Dragapult stays first and N's Zoroark last.
  - The largest change is Alakazam Dudunsparce, which drops from 56% to 48.5%: Dragapult beats it 64% under search
    against 53% under the raw net.
- **Search compresses the extremes slightly.** The standard deviation of the 15 cells is 13.4 pp under search
  against 15.4 pp under the net. N's Zoroark's worst matchups rise from 23-25% to 30-33%. That is the expected
  direction if pilot errors inflate lopsided matchups.
- **Against real metrics, over these 6 archetypes:** rho for search is +0.54 against top-8 share and +0.60 against
  share. For the net on the same pairs it is +0.37 and +0.31. With n = 6 the CIs are very wide (search vs top-8
  share: [+0.32, +0.94]).

Search is directionally a better judge, but this is not conclusive. I could not afford to run search over the
whole field: the 16x16 field at this precision would take about 25 hours on the laptop. So it is untested on
the decks where the net is most wrong (Crustle, Slowking, Honchkrow).

## 5. Verdict

**Not ready to pilot the deck builder on its own judgement.**

- The bot has **no detectable bias across the mainstream ex decks**:
  - The Dragapult family, Alakazam, Basic Box and Raging Bolt are ordered plausibly.
  - It correctly flags the two significant real under-performers.
  - Mirrors and seats are sane.
- Its overall agreement with reality is weak: **rho = +0.42 [+0.14, +0.62] against top-8 share** and +0.26 against
  share. The ceiling for those metrics is about 0.87-0.93.
- It makes **gross, confident errors on non-standard decks**:
  - Crustle is rated 81% while it won 0 of 26 events.
  - Slowking and Honchkrow are rated 15-16% while they make top cuts at or above expectation.
- Its matchups are far more lopsided than real top-cut matchups.
- A builder optimising against this pilot would drift toward Crustle-like anti-ex walls and away from
  sequencing-heavy engines, for reasons that are pilot artefacts.

**What would make it ready**

1. **Explain or fix the Crustle result before any builder run.**
   - Check game logs of Dragapult vs Crustle: does it place Phantom Dive counters on Crustle, and does it use
     non-ex attackers?
   - Add an engine test that ex-attack damage counters still land on Crustle.
   - If the engine is right, this is a pilot hole that the builder will exploit.
2. **Train the pilot on the decks it misplays.**
   - Deal Crustle, Slowking, Honchkrow and Rocket's Mewtwo more often (`env.extra_decks` / `extra_repeat`).
   - Add exploiters per archetype, so that both "playing X" and "playing against X" get practice.
   - Unit-test Seek Inspiration (`CopyAttack from MillTop`) and Rocket Feathers against rulings.
3. **Use search as the builder's judge for finalists.** Keep `verify.pilot` with mode=is, and consider search, or
   net+search agreement, for the final ranking. Search compresses pilot-error extremes and agrees better with
   reality on the top 6.
4. **Better ground truth.** Top-cut placings cannot rank archetypes (conversion reliability 0.09). Limitless
   online tournaments (play.limitlesstcg.com) publish round-by-round pairings. Archetype-vs-archetype match win
   rates from those would let us compare the bot's **matchup matrix** cell by cell, which is a much stronger
   check than this one.
5. **Re-run this check (`meta_check.py play` + `report`) on each new checkpoint.** Suggested pass bar:
   - no archetype more than 15 pp away from its search-pilot strength;
   - fewer than 15% of cells outside 25-75%;
   - rho against top-8 share of at least 0.6, with the CI excluding 0.3.
