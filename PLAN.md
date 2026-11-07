# Pokémon TCG AI: Best-in-Class Plan

*The Riftbound v2 plan adapted to the Pokémon TCG. Same recipe as the bots that
reached #1 on Showdown (mikumiku37, Jaxcalibur): an exact, very fast simulator →
a small deck-conditioned transformer → PPO self-play over a league, no search in
training → search only at play time. Plus a deck-building AI that uses the play
AI as pilot. Written 7 November 2026.*

## Why Pokémon is easier than Riftbound

- **Turns alternate strictly.** There is no chain, priority or showdown, and nothing is chosen simultaneously, so plain tree search over sampled worlds works and no payoff-table tricks are needed.
- **No layers, no replacement effects.** Almost every card is "do X when played", "attack for N + rider", or a once-per-turn ability.
- **The Standard pool is small once deduplicated:** 3,261 legal printings → **2,098 unique cards** (1,434 names).
- **Top play uses even fewer.** The top 32 decks at Regional Gdańsk (31 Oct 2026, 1,739 players) use only **184 distinct cards**.
- **Starting from scratch is fine.** There is no TypeScript oracle to port. The engine is written directly in Rust, and the official rules plus TCG Live replays serve as the referee.

## Where it stands (today)

| Piece | Status |
|---|---|
| Rust engine (`src/engine.rs`) | ✅ setup + mulligans, prizes, evolution rules, energy/retreat, weakness/resistance, all 5 special conditions + checkup, KOs, promotion, deck-out, first-turn rules, deck searches as real decisions, hidden-info `determinize()` |
| Speed | ✅ **~30,000 random games/s per core**, ~200,000/s on 16 cores. Heuristic bots: ~15,000/s per core. That is about 4× mikumiku's 7,000/s/core. Game state is a 1.6 KB `Copy` struct |
| Card effects as data | ✅ JSON effect vocabulary (~35 effect kinds) in `data/cards.json`, an original 67-card test pool |
| Real card data | ✅ `tools/import_standard.py` gives Standard H/I/J, deduplicated by gameplay text → `data/standard_cards.json` |
| Tournament decks | ✅ `tools/fetch_limitless.py 584` gives the top 32 lists matched to the pool → `decks/limitless/584/` |
| Bots | ✅ random, heuristic, greedy (1-turn lookahead + opponent reply), determinized MCTS |
| Deck AI | ✅ GA with a co-evolving hall of fame, MAP-Elites (type × energy × Pokémon-count cells), matchup matrix + Nash equilibrium tier list, single-swap coach, card impact |
| Tests | ✅ 3,000-game fuzz (card conservation, no stuck states), determinism, heuristic ≫ random |

Measured bot ladder (Fire vs Water starter decks, seats and decks swapped):
Heuristic beats Random 98%. Greedy beats Heuristic 53%. MCTS-200 beats Heuristic 55% and is 49% against Greedy.
**Search on top of a hand-written rollout policy has hit its ceiling.** Exactly
as with Riftbound, the network is what has to carry strength, which is Phase B.

---

## Phase A: Engine with the real cards (next)

1. **LLM pre-prune (cheap, do first).** An LLM reviews the 2,098 unique cards in batches against a fixed rubric and writes `data/prune.json` (keep / cut / unsure + one-line reason). Cut only *objectively* dominated cards:
   - vanilla or filler Basics/evolutions strictly worse than another card in the same line and type;
   - Trainers that another Trainer outdoes in every situation;
   - Stage 2 lines with no payoff.

   Anything played in a recent top-32 list is auto-keep. Anything with a unique effect is "unsure" and goes to simulation.
2. **Implement cards in priority order:**
   - the 184 tournament cards first, so the real metagame decks play;
   - then the "keep" list;
   - then "unsure".

   Each card gets JSON effects. New effect kinds are added to the vocabulary with a unit test each. Expect ~40–60 new kinds:
   - Stadiums;
   - more abilities (on-play, passive damage modifiers, "can't be damaged by");
   - tool variety;
   - special energy;
   - Tera / ex rules;
   - Mega ex;
   - ACE SPEC (1 per deck);
   - Radiant-style limits;
   - attack choices (snipe targets and discard choices become real decisions, like searches already are).
3. **Referee.**
   - A rules test per effect kind.
   - Card-by-card review by a second agent (the Riftbound card workflow).
   - Golden games: replay TCG Live / Limitless game logs move by move and check state.
4. **Speed stays ≥10,000 games/s/core** with the real pool (profile after each batch).

## Phase B: Play AI (the transformer)

The same design as Riftbound plan §7, adapted:

- **`ptcg-py` (PyO3):** a vectorised env with 4,096–8,192 games stepped together on CPU threads, observations as numpy arrays, one batched GPU forward per step.
- **Deck-conditioned transformer, ~5–10M params.** Tokens:
  - your decklist (copies left in deck);
  - every visible card (learned name embedding + stats + state);
  - hidden-card markers;
  - player tokens (prizes, hand/deck size, per-turn flags);
  - the game token;
  - the last 16 events.

  Each legal action is a token and gets scored. Heads: policy, value, opponent's next action, hidden-card guess, opponent-decklist guess.
- **Warm start** by behaviour cloning from MCTS games on tournament decks.
- **PPO + GAE** with reward 1/0 at game end only.
  - League: 50% self, 50% past snapshots weighted by PFSP.
  - Decks drawn from the tournament pool plus Phase C's decks.
  - Gate: the network alone beats MCTS.
- **Play-time search:** pUCT over 16–32 sampled worlds (hidden-card head), cut off after surprising opponent actions. Expect +100–150 Elo.

Budget: at ~100k env games/s on 16 cores the CPU is not the limit. The GPU update is. Budget about 2 days on one RTX 4090/5090 for ~300M games.

## Phase C: Deck AI

The tools already exist (`evolve`, `mapelites`, `meta`, `coach`). The upgrades:

1. **Pilot = network** (from Phase B). Finalists are confirmed with network + search and several snapshots, which guards against exploit decks.
2. **Field = the real metagame** (Limitless top lists, weighted by share), plus hall of fame.
3. **DSA-ME surrogate:** a network predicts a deck's win rate, MAP-Elites searches the surrogate, and the simulator verifies the top candidates.
4. **Simulation pruning:** cards that never enter any elite (`mapelites` already prints this) or have negative impact get dropped from the search pool. This is the empirical second pass after the LLM pre-prune.
5. **Outputs:**
   - tier list (equilibrium);
   - best response to an expected field;
   - tech-card suggestions;
   - Bo3 tournament simulation.

## Milestones

| # | Done when |
|---|---|
| A1 | LLM pre-prune list written; the 184 tournament cards implemented; all 32 Gdańsk lists load and play |
| A2 | Golden-game replay matches on 100 real games |
| B1 | `ptcg-py` env stable at 4k parallel games |
| B2 | Network alone beats MCTS-1000 on tournament decks |
| B3 | Network + search beats network alone |
| C1 | MAP-Elites with network pilot on the real pool; tier list matches/predicts real results |

## Sources

- Regional Gdańsk 2026 results: https://limitlesstcg.com/tournaments/584
- Card data: https://github.com/PokemonTCG/pokemon-tcg-data (snapshot 16 Sep 2026, through 30th Celebration)
- 2026 rotation (G out, H/I/J legal from 10 Apr 2026): https://www.pokeguardian.com/2925613_pokemon-tcg-standard-format-rotation-announced-for-april-10-2026-cards-with-g-regulation-mark-no-longer-legal
- Related engines: https://github.com/pjf-dev/professor (Rust), https://github.com/keeshii/ryuu-play (TypeScript), Kaggle PTCG AI Battle (cabt engine)
- Bots and deck-building research: see the Riftbound plan's sources (Jaxcalibur, mikumiku37, MAP-Elites, DSA-ME).
