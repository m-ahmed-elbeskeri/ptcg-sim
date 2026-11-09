# ptcg: fast Pokémon TCG simulator, bots and deck builder

A Rust rules engine built for AI training (~30k games/s per core), with search
bots and a deck-building AI that plays thousands of games to find strong decks.
See [PLAN.md](PLAN.md) for the roadmap: real cards, then the transformer and PPO
play AI, then a network-piloted deck AI.

## Build

```bash
cargo build --release
```

```bash
cargo test --release
```

## Commands (`target/release/ptcg.exe <cmd>`)

| Command | What it does |
|---|---|
| `bench` | engine speed |
| `play --a greedy --b heuristic --deck-a decks/starter/fire.txt --deck-b decks/starter/water.txt` | one game with a full log |
| `arena --a mcts:300 --b greedy --deck-a … --deck-b … --games 500` | bot vs bot (seats and decks swapped per seed) |
| `evolve --seeds decks/starter --gens 30 --pop 48` | surrogate-assisted genetic deck search vs a co-evolving, Nash-weighted field → `decks/evolved/` |
| `mapelites --seeds decks/starter --iters 4000` | best deck per style cell (sliding boundaries) → `decks/elites/` |
| `meta --decks decks/evolved --pilot greedy` | matchup matrix + equilibrium tier list |
| `coach --deck decks/starter/fire.txt --field decks/starter` | single-swap improvements |

Pilots: `random`, `heuristic`, `greedy[:worlds]`, `mcts[:iters]`. The arena compares **decks** when both pilots are the same and **pilots** otherwise.

## How the deck builder works (`src/builder.rs`, `src/surrogate.rs`)

1. **Field.** Opponents are:
   - the real metagame (`--meta DIR`, weights in `weights.txt`);
   - plus a hall of fame of past champions.

   Every few generations the field is re-weighted toward its **Nash equilibrium**, so decks are judged against what is actually strong.
2. **Paired seeds + racing.** Every candidate plays the same deals. Successive halving gives most games to the contenders (`--games`, `--race`).
3. **Objective.** One of:
   - `mean` win rate;
   - `robust:λ` (mean − λ·spread across matchups, the default);
   - `worst:q` (average of the worst q of matchups).
4. **Matchup surrogate.** An ensemble of DeepFM nets learns P(deck A beats deck B) from both lists: card values, card-pair synergy, and counters. It stays valid when the field changes.
   - Each generation it screens `--oversample`× more mutants than are simulated and picks by UCB (prediction + β·uncertainty).
   - Its per-card values steer mutations: good cards are added more, weak ones cut more.
5. **MAP-Elites** keeps the best deck per style cell (type × energy count × Pokémon count). Cell edges slide to the quantiles of decks actually found.
6. **Verification.** Finalists are re-tested on fresh seeds with several pilots (`--verify-pilots`) and ranked by the worst pilot. Large gaps are flagged as pilot-sensitive (likely exploiting a bot's blind spot).
7. **Report.** It lists the cards the model would add next and the weakest cards in the list, the top synergies, and the best answers to the field's most-played cards.

On the test pool, this builder's deck beats the plain GA's deck (same number of games simulated) 63.8% ± 1.7% with greedy pilots and 60.3% ± 5.5% with MCTS pilots.

## Card data

- `data/cards.json`: the original test pool (67 cards) in the engine's effect language. Each card is a JSON object whose effects are listed in `src/cards.rs` (`Effect`).
- `data/standard_cards.json`: the real Standard pool (H/I/J), deduplicated, from:

  ```bash
  python -I tools/import_standard.py external/pokemon-tcg-data data/standard_cards.json
  ```

  Not yet playable: each card's text still has to be written as engine effects (PLAN.md, Phase A).
- `decks/limitless/584/`: top 32 lists from Regional Gdańsk, from:

  ```bash
  python -I tools/fetch_limitless.py 584 --top 32
  ```

  Tournaments of another card pool (pre-April-2026-rotation Standard with G-mark cards, Expanded) are detected by
  their lists (fewer than half fit the pool) and written to `decks/limitless_offformat/` instead.
- `decks/limitless_jp/<id>/`: Japanese City League top-8 lists (Japan plays the next set first), e.g. the
  Mega Kangaskhan ex / Talonflame ex decks; `decks/limitless_jp/meta.json` has the archetype shares and the cards
  with no English printing yet (lists with one are kept but not converted):

  ```bash
  python -I tools/fetch_limitless_jp.py --days 14 --top 8 --lists kangaskhan-mega,talonflame
  ```

  `tools/build_pool.py` converts both to `decks/real/<id>/` and `decks/real/jp<id>/`.

## Layout

- `src/engine.rs`: rules
- `src/state.rs`: fixed-size `Copy` game state
- `src/bots.rs`: agents
- `src/deck.rs`: legality, mutation, I/O
- `src/builder.rs`: GA, MAP-Elites, meta, coach
- `src/par.rs`: threads
