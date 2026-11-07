# ptcg_py: Python bindings for the ptcg engine (Phase B)

This is a vectorised Pokémon TCG environment for reinforcement learning. Thousands of games step
together on Rust threads (rayon, with the GIL released). Each step returns:

- the acting seat's observation, as entity tokens;
- its legal actions, as fixed-width action tokens a transformer can score.

The crate lives apart from the engine. It depends on `ptcg = { path = ".." }` and has its own
`[workspace]` and target directory.

## Build

```bash
cd py
CARGO_TARGET_DIR=/c/Users/A/Downloads/PokemonTCG/py/target cargo build --release
cp target/release/ptcg_py.dll ptcg_py.pyd        # Linux: libptcg_py.so -> ptcg_py.so
```

The build uses pyo3 0.30 (abi3-py39, `extension-module`), numpy 0.30 and rayon.

Use it from Python by putting `py/` on `sys.path` (the scripts in `python/` do this). Under
`python -I` the scripts also add the user site-packages back to `sys.path`, because that is where
numpy and torch are installed on this machine.

## API

```python
import ptcg_py, numpy as np
env = ptcg_py.VecEnv(pool_path, deck_paths, n_envs=1024, seed=0, threads=0,
                     max_tokens=128, max_actions=128, track_info=True, strict=False)
env.reset()
obs = env.observe()                 # dict of numpy arrays, one row per env
out = env.step(actions)             # actions: (n_envs,) int, an index < obs["n_actions"][i]
```

| Member | Meaning |
|---|---|
| `VecEnv(...)` | Loads the card pool JSON and the decks. Decks that fail to load are skipped and listed in `deck_errors`; pass `strict=True` to raise instead. `threads=0` means all cores. `track_info` keeps the engine's public-information memory, which the "opponent hand cards I have seen" tokens need. |
| `reset()` | Starts a new game in every env. Each seat gets a deck drawn uniformly from the list. Bot seats then play up to the first learner decision. |
| `observe()` | Encodes the seat that must act in every env. Turns strictly alternate and bot seats are played inside Rust, so **every env has exactly one acting row**: row `i` is env `i`. Returns the same buffers on every call, so `.copy()` anything you keep. |
| `step(actions)` | Plays one action per env. Bot seats then move until a learner seat must decide. A finished game is reset at once with new random decks, so the next `observe()` row is the new game. Returns `reward (N,2) float32` per seat (+1 win, 0 loss, 0.5 draw at game end, 0 otherwise), `done (N,) bool`, `turns (N,) int32` (turn count of the finished game), and `winner (N,) int8` (-1 not done, 0/1, 2 draw). The rewards of a finished game sum to 1. |
| `set_bot(seat, kind, envs=None)` | Makes `seat` a Rust bot in the listed envs (all by default). `kind` is one of `"random"`, `"heuristic"`, `"greedy[:worlds]"`, `"mcts[:iters]"`, or `None` for learner. An env cannot have two bot seats. Use it for bot-league opponents; self-play is the default (no bots). |
| `bots()` | Bot kind per env and seat. |
| `describe_actions(i)` | Human-readable legal actions of env `i`, in action-token order. |
| `deck_ids()`, `deck_paths`, `deck_errors`, `n_decks` | Which decks each env is playing. |
| `card_table()` | Static card features: `(ints (n_cards, 8), floats (n_cards, 24))`. |
| `card_names()` | Card labels by id. |
| `leak_check(samples=4)` | Re-deals the acting seat's hidden cards (`Game::determinize`) and re-encodes. Returns the number of envs whose observation or action tokens changed; it should be 0. |
| `stats()` | `(tokens dropped, actions dropped, max legal-action count seen)`. |
| `games_played()`, `n_envs`, `n_cards`, `max_tokens`, `max_actions` | Counters and sizes. |
| `ptcg_py.layout()` | The layout constants: `N_SLOTS`, `NI`, `NF`, `NAI`, `NAF`, `kinds`, `zones`, `verbs`, … |

### `observe()` arrays

`N` = n_envs, `T` = max_tokens, `A` = max_actions.

| Key | Shape / type | |
|---|---|---|
| `tok_int` | (N, T, 8) int32 | Categorical token fields. Card ids are stored as **id + 1**, so 0 means none. |
| `tok_float` | (N, T, 48) float32 | Numeric token fields, roughly scaled to [0, 1]. |
| `tok_len` | (N,) int32 | Tokens used. The rest is zero padding (kind 0). |
| `act_int` | (N, A, 10) int32 | Action tokens. |
| `act_float` | (N, A, 4) float32 | Action token numbers. |
| `act_mask` | (N, A) bool | True for the first `n_actions` rows. |
| `n_actions` | (N,) int32 | Legal actions, capped at A. |
| `seat` | (N,) int32 | The acting seat (0/1). |
| `env` | (N,) int32 | The env id, which is always `arange(N)`. |

## Observation tokens

The observation shows only what the acting seat (`me`) can see:

- its hand;
- everything in play, both discards, the Stadium, the Trainer being played and a card waiting
  for its recipient;
- the cards its current decision lets it look at (its deck while searching it, a revealed
  opponent hand, the top N cards);
- held cards it searched;
- cards of its own deck whose position it knows;
- opponent hand cards it has seen.

Everything else appears only as counts. `leak_check()` tests this.

Owner fields are relative: 0 = me, 1 = opponent.

**Token order:** GAME, PLAYER(me), PLAYER(opp), POKEMON (mine then theirs, by slot), attached
energy, stadium / in-flight / pending, my hand, looking-at, held, known deck cards, opponent's
known hand, HIDDEN counts, DECKLIST, discards. A token that does not fit in `T` is dropped from
the end (discards go first) and counted in `stats()`. The GAME token is always token 0.

`tok_int` fields:

| kind (field 0) | 1 | 2 | 3 | 4 | 5 | 6 | 7 |
|---|---|---|---|---|---|---|---|
| 1 GAME | effect card that opened the choice +1 | phase (1 setup, 2 main, 3 promote, 4 choose, 5 over) | choice kind +1 | purpose +1 | choice source zone (`Src`) +1 | choice destination (`Dst`) +1 | attacking card +1 (attack in progress) |
| 2 PLAYER | Supporter played this turn +1 | 0 | owner | 0 | last attack's card +1 | 0 | 0 |
| 3 POKEMON | card +1 | zone (3 active, 4 bench) | owner | slot +1 | tool +1 | card under it +1 | card two under +1 |
| 4 CARD | card +1 | zone | owner | slot +1 (attached only) | 0 | 0 | 0 |
| 5 HIDDEN | 0 | zone | owner | 0 | 0 | 0 | 0 |
| 6 DECKLIST | card +1 | 16 | 0 (me) | 0 | 0 | 0 | 0 |

CARD tokens are **aggregated**: one token per (card id, zone, owner, slot), with
`float[0] = copies / 4`.

Zones (`layout()["zones"]`):

| Code | Zone |
|---|---|
| 1 | hand |
| 2 | discard |
| 3 | active |
| 4 | bench |
| 5 | attached energy |
| 6 | stadium |
| 7 | deck (count) |
| 8 | prizes (count) |
| 9 | deck_top_known |
| 10 | deck_bottom_known |
| 11 | looking_at (the current choice's region) |
| 12 | in_flight Trainer |
| 13 | pending |
| 14 | held |
| 15 | hand_known (opponent hand cards I have seen) |
| 16 | decklist |

HIDDEN tokens: my deck (unknown part), my prizes, opponent's hand (unknown part), opponent's deck,
opponent's prizes. Each has `float[0] = count / 10`.

DECKLIST tokens: one per distinct card of my list. `float[0]` = copies in the list / 4.
`float[1]` = copies still in deck or prizes / 4. My own deck and prizes together are a known
multiset, so this leaks nothing.

`tok_float` fields:

- **GAME**:

  | Field | Meaning |
  |---|---|
  | 0 | turn / 50 |
  | 1 | I went first |
  | 2 | it is my turn |
  | 3 | choice step / 4 |
  | 4 | picks left / 10 |
  | 5 | min / 10 |
  | 6 | picked / 10 |
  | 7 | may pick own side |
  | 8 | may pick opponent's side |
  | 9 | lo / 10 |
  | 10 | n_opts / 10 |
  | 11 | look / 10 |
  | 12 | (ctx_slot + 1) / N_SLOTS |
  | 13 | choice reads my zones |
  | 14 | attack_only |
  | 15 | attack in progress |
  | 16 | stadium in play |
  | 17 | it is my stadium |
  | 18 | held cards / 8 |
  | 19 | fraction of max turns left |
  | 20 | aux / 10 |
  | 21 | a card is pending |

  Fields 3–13 and 20–21 are set only during my choice.
- **PLAYER**:

  | Field | Meaning |
  |---|---|
  | 0 | prizes / 6 |
  | 1 | hand / 10 |
  | 2 | deck / 30 |
  | 3 | discard / 30 |
  | 4 | Pokémon in play / N_SLOTS |
  | 5 | energy attached this turn |
  | 6 | Supporter played |
  | 7 | retreated |
  | 8 | stadium played |
  | 9 | lost a Pokémon last turn |
  | 10 | item-locked |
  | 11 | evolve-locked |
  | 12 | stadium-locked |
  | 13 | needs to promote |
  | 14 | went first |
  | 15 | is the current player |
  | 16–20 | Active's status bits (poison, burn, asleep, paralyzed, confused) |
  | 21 | known deck top / 10 |
  | 22 | known deck bottom / 10 |
  | 23 | attacks this turn |
  | 24 | stadium action used |
  | 25 | owns the stadium |
  | 26 | mulligan draws pending / 6 |
  | 27 | prize bonus |
  | 28 | KO flag |
  | 29 | legacy used |
- **POKEMON**. Here `E` = 3 and `R` = 3 + N_TYPES = 13:

  | Field | Meaning |
  |---|---|
  | 0 | damage / 100 |
  | 1 | max HP / 100 |
  | 2 | HP left / 100 |
  | `E`..`E`+N_TYPES | energy units by type / 4 |
  | `R` | any-type units / 4 |
  | `R`+1 | total units / 4 |
  | `R`+2 | attached energy cards / 4 |
  | `R`+3 | stage / 2 |
  | `R`+4 | stack depth / 3 |
  | `R`+5..`R`+9 | status bits (Active only) |
  | `R`+10 | entered this turn |
  | `R`+11 | turns in play / 10 |
  | `R`+12 | ability used this turn |
  | `R`+13 | can't attack |
  | `R`+14 | can't retreat |
  | `R`+15 | shielded |
  | `R`+16 | damage reduced |
  | `R`+17 | attacks weakened |
  | `R`+18 | retreat cost / 4 |
  | `R`+19 | prize value / 3 |
  | `R`+20 | is Active |
  | `R`+21..`R`+24 | energy missing for attack 0–3 / 4 (-1 if the attack doesn't exist) |
  | `R`+25..`R`+28 | ex / mega / tera / rule box |
  | `R`+29 | healed this turn |
  | `R`+30 | attack-locked |
  | `R`+31 | moved up this turn |
  | `R`+32 | cost raised |
  | `R`+33 | no Weakness |
  | `R`+34 | retaliation |
- **CARD**: field 0 = copies / 4.
- **HIDDEN**: field 0 = count / 10.
- **DECKLIST**: field 0 = copies in the list / 4, field 1 = copies still in deck or prizes / 4.

## Action tokens

Each legal action is one token, in `describe_actions(i)` order. `step()` takes the row index.

`act_int` fields:

| Field | Meaning |
|---|---|
| 0 | verb (see the table below) |
| 1 | source card +1: the hand card played, the picked card, the Pokémon using an ability, retreating or attacking, or the stadium |
| 2 | target side: 0 none, 1 mine, 2 opponent's |
| 3 | target slot +1 |
| 4 | card at the target slot +1 |
| 5 | option +1: attack index, PickOpt value, or Trainer mode |
| 6 | choice kind +1 (during a choice) |
| 7 | card whose effect opened the choice +1 |
| 8 | **source token index** into this row's observation tokens (-1 none): the aggregated hand/discard/looking-at/attached card token, or the Pokémon token |
| 9 | **target token index** (-1 none): the Pokémon token of the target slot |

Fields 8 and 9 let a pointer-style policy gather the trunk's output at the entities an action
touches.

Verbs (`layout()["verbs"]`):

| Code | Verb |
|---|---|
| 1 | setup_active |
| 2 | setup_bench |
| 3 | setup_done |
| 4 | play_basic |
| 5 | evolve |
| 6 | attach |
| 7 | trainer |
| 8 | ability |
| 9 | retreat |
| 10 | attack |
| 11 | end_turn |
| 12 | promote |
| 13 | pick |
| 14 | stop_pick |
| 15 | pick_slot |
| 16 | pick_opt |
| 17 | stadium_act |
| 18 | other (a new engine variant) |

`act_float` fields:

| Field | Meaning |
|---|---|
| 0 | PickAmount value (lo + k) / 10, or PickOpt index / 10 |
| 1 | attack base damage / 100 |
| 2 | attack cost / 4 |
| 3 | is a pass (end turn, stop pick, setup done) |

## Card table (`card_table()`)

- **ints**: kind (0 Pokémon, 1 Item, 2 Supporter, 3 Tool, 4 Stadium, 5 Energy), stage,
  type +1, weakness +1, resistance +1, retreat, prizes, name_id.
- **floats**:

  | Field | Meaning |
  |---|---|
  | 0 | hp / 100 |
  | 1–7 | tag bits (ex, mega, tera, ace spec, rule box, ancient, future) |
  | 8 | number of attacks |
  | 9–14 | (damage / 100, cost / 4) for attacks 0–2 |
  | 15 | provides total |
  | 16 | provides any |
  | 17 | basic energy |
  | 18 | has ability |
  | 19 | discard cost |
  | 20 | not fully encoded |
  | 21 | has modes |
  | 22 | HP bonus / 100 |
  | 23 | play pair |

Row `c` is card id `c`. Token card fields hold `c + 1`, so index `card_table` with
`tok_int[..., 1] - 1`, or prepend a zero row.

## Engine changes

All sizes come from the engine. `N_SLOTS` is read from `Player::new().slots.len()`, and
`N_TYPES` comes from `ptcg::cards`. Growing the Bench from 6 to 9 slots only changes array sizes
and the `slot` embedding range.

A new `Action` variant encodes as verb 18. New `ChoiceKind`, `Purpose`, `Src` or `Dst` variants
need no code: they get a new category id.

## Scripts (`python/`)

| Script | What it does |
|---|---|
| `random_agent.py --games 10000 [--bot heuristic] [--leak-check]` | Pure-numpy random play. Checks that rewards sum to games played. |
| `bench.py --envs 1024 4096 --seconds 10` | env-steps/s for `step()` + `observe()`. |
| `torch_sanity.py` | One forward pass of a small transformer over the tokens. Exits cleanly without torch. |

## Performance

Measured on 7 Nov 2026 with 16 threads, the real pool (`data/real_cards.json`), all 724
`decks/real` lists and random actions. Each env-step is one `step()` plus `observe()` for one env.

| n_envs | env-steps/s | games/s | step / batch | observe / batch |
|---|---|---|---|---|
| 1024 | ~320–355k | ~1.6–1.75k | 0.8 ms | 2.2 ms |
| 4096 | ~270k | ~1.1k | 2.2 ms | 12.7 ms |

`observe()` dominates and is memory-bound: it writes 36 KB of buffers per env at T = A = 128.
Only rows dirtied by the previous call are re-zeroed. A smaller `max_tokens` / `max_actions`
helps. In random play the mean was about 57 tokens, no token was dropped, and the most legal actions seen was 48.
