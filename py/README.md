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
| `leak_check(samples=4)` | Re-deals the acting seat's hidden cards (`Game::determinize`) and re-encodes. Returns the number of envs whose observation or action tokens changed; it should be 0. With the environment variable `PTCG_LEAK_DEBUG=1` (read once, when the first game starts) every env also records its game, and each leak is printed to stderr: both states, the differing token rows / actions with card names, and the game trace (`py/src/leakdbg.rs`). |
| `stats()` | `(tokens dropped, actions dropped, max legal-action count seen)`. |
| `games_played()`, `n_envs`, `n_cards`, `max_tokens`, `max_actions` | Counters and sizes. |
| `ptcg_py.layout()` | The layout constants: `N_SLOTS`, `NI`, `NF`, `NAI`, `NAF`, `kinds`, `zones`, `verbs`, … |
| `teacher_actions(kind, seed=0, envs=None)` | Bot moves for imitation, see below. |
| `record_bot_moves(cap=4096)`, `bot_moves()` | Record the decisions of bot seats with their observations, see below. |
| `hidden_labels(k=64)` | **Training-only** true hidden zones, see below. |
| `resign(envs, seats=None)`, `adjudicate(envs, margin=0.0, soft=False)` | End games early from Python, see below. |

### Training extras

These calls were added without changing anything above: with or without them, `observe()` /
`step()` return byte-identical arrays (`py/tests/equiv_check.py --probe` calls them all through every
scenario and still matches the build without them). `py/tests/extras_check.py` tests them.

- **`teacher_actions(kind, seed=0, envs=None) -> int32 (N,)`**: the move the Rust bot `kind`
  (`"random"`, `"heuristic"`, `"greedy[:worlds]"`, `"mcts[:iters]"`) would play for each env's acting
  seat, as an index into the current action tokens (always `< n_actions`). The bot plays from that
  seat's view only (greedy / MCTS search `determinize`d copies), offered the first `max_actions` legal
  actions, which are exactly the ones the learner can pick. Nothing is played and no env RNG is consumed.
  The bot's RNG is `mix(seed, env, game/decision counter)`, so pass a new `seed` per call. Envs not in
  `envs` get -1. It runs batched on the env thread pool with the GIL released. Cost per call at 256
  envs on a loaded 16-thread machine (mean 5 legal actions): random / heuristic 0.14 ms, greedy:1 23 ms,
  greedy:2 48 ms, mcts:50 0.67 s, mcts:200 2.7 s.
- **`record_bot_moves(cap=4096)` / `bot_moves()`**: while `cap > 0`, every decision a bot seat makes
  inside `step()` / `reset()` / `set_bot()` / `resign()` / `adjudicate()` is stored per env (at most
  `cap` rows until drained), together with the observation that seat would get from `observe()`.
  `bot_moves()` drains them as a dict of `M` rows: the observe() arrays (`tok_int`, `tok_float`,
  `tok_len`, `act_int`, `act_float`, `act_mask`, `n_actions`, padded to T / A), plus `seat`, `env`,
  `game` (the env's finished-game count when the move was made), `turn`, `action` (the chosen
  action-token index) and `bot` (0 random, 1 heuristic, 2 greedy, 3 mcts). `dropped` counts
  decisions over the cap or past `max_actions`. Games against bots then provide imitation data.
  `cap=0` (the default) turns recording off.
- **`hidden_labels(k=64)`**: **training only. Never feed it to the policy or value net**: it is the
  ground truth the acting seat cannot see, and `leak_check()` does not cover it. Row `i` = env `i`,
  relative to the acting seat (`seat`), in every game including games against bots. For each zone
  `opp_hand`, `opp_deck` (the opponent's remaining deck), `opp_prize`, `my_prize`, `my_deck` and `opp_list`
  (the opponent's full decklist) it returns `<zone>_ids (N, k) int32` (distinct card id + 1 sorted by
  id, 0 = padding), `<zone>_cnt (N, k) int32` (copies) and `<zone>_n (N,) int32` (cards in the zone).
  `truncated` counts distinct cards that did not fit; `k >= 60` never truncates.
- **`resign(envs, seats=None)`**: the listed envs' `seats` (default: the acting seat) concede, and
  the other seat wins.
- **`adjudicate(envs, margin=0.0, soft=False)`**: scores the listed games with the engine's static
  evaluation `ptcg::bots::evaluate` from seat 0. That evaluation uses public information only:
  prizes taken, board HP / energy / stages, hand and deck sizes. Seat 0 wins if `v > margin`, seat 1
  wins if `v < -margin`, and otherwise the game is a draw. `soft=True` instead pays
  `reward = (p, 1 - p)` with `p = sigmoid(v / 150)`; `winner` stays the hard result.

  Both calls end the games at once and reset them with new decks. Bot seats then play up to the next
  learner decision. Each returns a `step()`-style dict (`reward (N, 2)`, `done`, `turns`, `winner`) for
  **all** envs. That dict also includes results still pending from `set_bot()`, and envs that did not
  end have `done = False` and zero reward. Rewards sum to 1.

### Human-play view (`py/src/view.rs`)

Module functions for the browser UI (`py/python/play/server.py`). Additive: `observe()` / `step()` are byte-identical
with or without them (`equiv_check.py --probe --search-probe --view-probe` vs the build without: IDENTICAL).

- **`view_json(env, i, seat=None, final_=False) -> str`**: JSON of everything `seat` (default: the acting seat) may
  see in env `i`: both players' Pokémon (card, cards under it, HP / damage, attached Energy with units by type,
  Tools, Special Conditions, Retreat Cost, attacks with cost / damage / energy missing / usable, Ability used /
  usable, turn flags), own hand, opponent hand count + the cards the seat has seen, deck counts + known positions,
  Prizes left + face-up / looked-at Prizes, discard piles, Stadium, in-flight / pending card, the cards the current
  pick looks at, held cards, turn / phase / whose turn / Supporter / Energy / retreat flags, a prompt describing the
  pending decision, and (when the seat acts) the first `max_actions` legal actions with `describe()` text and verb,
  plus structured fields for the UI's direct manipulation: `hand` + `card` (the hand card it plays), `side`
  ("you" / "opp") + `slot` (the target Pokémon), `attack` + `attacker`, Trainer `mode`, `opt` / `amount` (PickOpt),
  `card` (Pick). They only name what `describe()` already names. `final_=True` returns the last finished game (see `keep_final`) with `end_reason`.
- **`keep_final(env, on)`**: each env keeps a copy of its last finished game (off by default).
- **`cards_json(env) -> str`**: static metadata of every pool card (id, key = printing id, name, kind, HP, attacks…).
- **`view_leak_check(env, samples=4, seat=None, seed=0) -> int`**: envs whose view changes when the seat's hidden
  cards are re-dealt (`Game::determinize`); must be 0. `py/tests/view_check.py` runs it through random play.

### Search copies (`SearchPool`)

Determinized game copies for play-time search (network-guided pUCT in `python/search/`). Additive:
`spawn` only reads a `VecEnv`; its games, RNGs and buffers are never touched, so `observe()` / `step()` stay
byte-identical (`py/tests/equiv_check.py --probe --search-probe` against a build without search: IDENTICAL).

```python
sp = ptcg_py.SearchPool(env, model="env", threads=0, skip_forced=True)
h = sp.spawn(env, env_ids, k, seed)      # int64 handles, len(env_ids) * k, env-major
o = sp.observe(h)                        # observe() arrays (rows = handles) + terminal (M,) bool, winner (M,) int8
h2 = sp.expand(h, actions)               # copies of h with action-token index actions[i] played; h unchanged
sp.free(h); sp.clear(); len(sp)
sp.describe_actions(handle); sp.zones(handle)             # debugging
sp.leak_test(env, env_ids, k=4, seed=0, alt_seeds=4)      # -> (differing pairs, pairs)
# per-simulation determinization (mode=is)
sp.set_roots(env, env_ids, alt=None)     # root r = env_ids[r]: position, acting seat, its decklist posterior
h, k = sp.sample(roots, seeds)           # one fresh world per (root, seed); k = sp.keys(h)
k = sp.advance(h, actions)               # play action-token indices IN PLACE (+ forced moves); -> keys dict
k = sp.keys(h)                           # keys (M, A) int64 action identities (-1 pad), n_actions, seat, terminal, winner
```

- **spawn** makes `k` copies of each env's current position from its **acting seat's view**:
  `Game::determinize_with` (the opponent's hidden hand / deck / Prizes sampled from the decklist posterior of
  `model` given what the seat has seen; the seat's own unknown deck order and Prizes re-dealt; the game RNG
  re-seeded, so future draws and coin flips are fresh samples), then every hidden position of both players is
  re-dealt from its sorted multiset with an RNG seeded from `seed` only. A copy is therefore a function of
  (the seat's view, `seed`). Copy `j` of env `i` uses `mix(seed, i, j)`.
- `model`: `"env"` (default) = the env's own deck lists as the opponent prior (the distribution the env deals
  from), a directory of lists, or `"oracle"` (`Game::determinize`: re-deals the opponent's TRUE remaining
  cards, i.e. leaks its list; for comparison only).
- A copy's opponent seat is encoded with the **sampled** list as its DECKLIST tokens (every card it owns in
  the copy); the spawning seat keeps its real list.
- **expand** steps `actions[i]` (an index `< n_actions`), then, with `skip_forced`, every decision that has
  exactly one legal action. Terminal: the game is over (winner 0/1), no legal action, or 4000 decisions after
  the spawn (draw, winner 2); terminal rows have `n_actions = 0`.
- **leak_test** draws alternative real games the seat cannot tell apart from the real one (opponent's hidden
  cards, i.e. its decklist, re-sampled; own unknown cards re-dealt) and checks that copies spawned from them
  with the same seed are identical (both seats' hidden zones, sampled lists, game RNG, the acting seat's
  tokens). `py/tests/search_check.py` runs it over 120 random-play steps × 128 envs: 0 / 3072 differ with
  `model="env"` (the oracle model differs by design).
- **set_roots / sample** (ISMCTS): `sample` runs the same copy construction as `spawn` from a stored root,
  one world per seed, so a world is a function of (the root seat's view, seed) and everything hidden from
  the root seat -- the opponent's hand / deck / Prizes (posterior sample), the seat's own deck order and
  Prizes, the game RNG -- is fresh per simulation: draws, shuffles and coin flips after the root differ across
  seeds and repeat exactly for a replayed seed. `alt` roots at an alternative true game the seat cannot tell
  apart (leak tests). `clear()` frees copies, not roots.
- **keys**: `action_key` = `Action::parts` with hand indices replaced by the card id there:
  `verb << 40 | source << 20 | target`. Stable across worlds (hand order changes when hidden cards are
  drawn); two copies of a card in hand share a key (the same move).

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

## Play-time search (`python/search/`)

AlphaZero-style pUCT with the trained net as prior and leaf evaluator, over determinized copies
(`puct.py`, docstring has the details):

- per real env, `dets` copies (`SearchPool.spawn`, see above), one tree per copy; root visit counts are
  summed over the copies and the most visited action is played (ties: prior). `sims` = simulations **per
  copy** (so `sims × dets` leaf evaluations per move);
- nodes are states. A copy's RNG is part of its state, so draws / coin flips inside a tree are one fixed
  sample of the chance outcomes; different copies sample different hidden cards and chance outcomes, and the
  root aggregation averages over them (PIMC-style ensemble determinization, with the usual strategy-fusion
  caveat);
- every node is evaluated by the same net from the seat that acts there (opponent nodes from the opponent's
  view of the copy, with its sampled hand and list): prior = softmax over its action tokens, value =
  sigmoid(value logit) = P(that seat wins). Values are backed up per edge from the choosing seat's view
  (`1 - v` across seats), so turn passing needs no special case. Terminals score 1 / 0 / 0.5;
- selection `Q + c·P·sqrt(N+1)/(1+N)`, unvisited Q = node value − `fpu`; optional root Dirichlet noise
  (`dir=alpha`), `leaves>1` = several descents per wave with virtual loss, `temp>0` samples by visits;
- all trees of all envs advance in lockstep: one `expand` + one `observe` + one batched forward per wave.

That is `mode=det` (the default). `mode=is` (`ismcts.py`, docstring has the details) is open-loop
Information Set MCTS that cannot plan around a fixed imagined future:

- **a fresh world per simulation**, not per tree: `SearchPool.set_roots` once per move, then every
  simulation `sample`s a new determinization from the root seat's information (opponent's hidden cards from
  the decklist posterior, own unknown deck order / Prizes, fresh game RNG). Draws, shuffles and coin flips
  inside a simulation come from its world, so they vary across simulations (no strategy fusion over chance;
  draw-then-decide lines are valued by their average over draws);
- **one tree per env keyed by action sequence**: a node is (parent, action key, acting seat), edge stats are
  pooled over every world through it. Action keys (`SearchPool.keys`) are world-independent (card ids, not
  hand indices); identical keys in one world are one move;
- **availability counts**: legal sets differ across worlds, so each edge counts the node visits in which it
  was legal and selection is `Q + c·P'·sqrt(avail)/(1+N)` (P' = prior renormalised over the actions legal in
  this world; with an always-legal action set this is the usual pUCT). Unvisited Q = node's mean net value −
  `fpu`;
- a simulation stops at a node reached for the first time, or at a known node whose world has an action
  without a prior yet; that world is encoded from its acting seat (opponent nodes: the opponent's view of the
  sampled world) and evaluated: its priors fill the new keys, its value is backed up (terminals exact);
- `sims` = simulations per move (total; `dets` is ignored), `leaves` = simulations per env per wave
  (virtual loss: N counted at selection, W at backup). One `sample`, one `advance` per depth level, one
  `observe` and one batched forward per wave over all envs.

Players for evaluation (`player.py`): `net:<ckpt>[,greedy=1]`, `search:<ckpt>,mode=det,sims=64,dets=4,c=1.25,fpu=0,dir=0,leaves=1,temp=0,model=env,batch=512`,
`search:<ckpt>,mode=is,sims=128,leaves=4`, `bot:<kind>`. `batch` = max rows per forward (keep ≤ ~256 on a
4 GB card: bigger batches spill and get ~10× slower).

Checks (`py/tests/search_check.py`): besides `leak_test`, the IS search's root visit counts with fixed seeds
are identical when searched from alternative true games the root seat cannot tell apart (0 / 288 differ;
the `oracle` model as negative control differs, 33 / 288), a same-seed search replays identically, and moves
that draw cards for the root seat draw different cards across simulation seeds but identical ones for a
replayed seed.

```bash
python -I py/python/search/eval_search.py --player search:runs/long/best.pt,sims=32,dets=4 --opponents heuristic greedy:1 --games 200 --envs 64
python -I py/python/search/eval_search.py --player search:best.pt,sims=32 --vs net:best.pt --games 200
```

`--pool` / `--decks` default to this checkout's `data/` and `decks/real` (or, inside a
`.claude/worktrees/<name>` checkout without them, the main checkout's). `ms/move` is wall time of the
player's decisions divided by its moves (decisions of many envs are batched, so it is amortized; moves with
one legal action are not searched).

First result (8 Nov 2026, RTX 3050 Ti laptop, `runs/long/best.pt` at update 100, 100 games vs `heuristic`,
50 envs, both seats, same env seed; 95% Wilson intervals):

| Player | Win | ms / move (amortized) |
|---|---|---|
| raw net (sampled) | 57.0% [47.2, 66.3] | 0.9 |
| search sims=32, dets=4 | 68.0% [58.3, 76.3] | 70.7 |

`mode=is` vs `mode=det` (8 Nov 2026, same setup and env seed, machine otherwise idle, `batch=256`; games
are deterministic given the seeds, so a rerun reproduces the same results):

| Player | Win vs heuristic | ms / move (amortized) |
|---|---|---|
| det sims=32, dets=4 (128 sims) | 68.0% [58.3, 76.3] | 48.4 |
| det sims=64, dets=4 (256 sims) | 72.5% [63.0, 80.3] | 96.2 |
| is sims=48, leaves=4 | 64.0% [54.2, 72.7] | 82.5 |
| is sims=128, leaves=4 | 75.0% [65.7, 82.5] | 87.1 |

At about the same time per move (is sims=128 at 87 ms vs det 256 sims at 96 ms) the two are level within
noise: 100 games cannot separate them (intervals overlap almost fully), so the real comparison needs the
big eval. A `mode=is` simulation samples a world and replays its action path from the root (~4 `advance`
steps per simulation, plus Python tree bookkeeping), yet its ms/move barely grew from 48 to 128 sims
(82 → 87 ms): most of its cost here is per move, not per simulation (not profiled yet; likely
`set_roots`' posterior over all lists, per-call overheads and the root forward), so more sims are cheap.

### Search distillation (`search/distill_worker.py`, `train/distill.py`)

AlphaZero-style expert iteration: a worker process plays games with the ISMCTS search (`mode=is`) and writes the
search's decisions as training targets; the trainer adds a distillation loss on them after every PPO update. The
aim is the multi-turn engine lines PPO's one-step credit assignment rarely finds (Slowking's Seek Inspiration
set-up, Rocket Feathers sizing, `decks/meta_check/pilot_audit.md`).

**Worker** (interface used by `tools/vast/day.sh`; keep these entry points / keys):

```bash
python -I py/python/search/distill_worker.py --ckpt PATH --decks FILE.json --out DIR [--minutes M] [--sims 64] \
    [--leaves 4] [--envs 64] [--gpu-duty 0.3] [--refresh-ckpt-every 600]
```

- `--decks`: `{"decks": [{"pattern": "...", "weight": w}, ...]}` (written by the pilot-gap scorer). Patterns match
  the repo-relative deck paths like `env.deck_weights` (fnmatch, or a file-name substring without wildcards). Each
  game picks an entry by weight, then one of its lists uniformly, in a random seat; the opponent deck comes from the
  meta-weighted deal (`--deck-weights`, default `py/python/train/configs/meta_weights.json`). Games are planned
  through the env's match queue (`ptcg_py.schedule`). The file is re-read when it changes.
- **Who is searched** (`--search-seats`): `both` (default): both seats search, so a game gives twice the samples at
  the same cost per sample, the target deck faces a search-strength opponent (more realistic outcomes), and the
  meta decks' decisions are distilled too. `deck`: only the `--decks` seat searches; the opponent is the raw
  current net (Gumbel sampling) — more target-deck games per hour.
- **Recorded per searched decision** (positions with one distinct legal move are not searched): the acting seat's
  `observe()` arrays (exactly what the learner sees), legal mask, root visit distribution over legal actions
  (temperature 1; a key's visits split evenly over the action indices sharing it, e.g. two copies of a card), the
  search's root value (visit-weighted Q), the net's root value, seat, whether it is the `--decks` seat, deck entry,
  checkpoint update, and at game end the outcome for that seat (1 / 0 / 0.5). Moves played: most visited
  (`--play-temp 0`, default) with root Dirichlet noise (`--dir 0.3 --dir-eps 0.25`).
- **Shards** `DIR/shard_<time>_<seed>_<n>.npz` (format in `train/distill.py`'s docstring; token / action axes
  trimmed to the shard's max, zero padded), written atomically (tmp + rename) every `--shard-rows` (4096)
  decisions of finished games or `--shard-secs` (300 s); oldest deleted beyond `--max-shards` (400) / `--max-gb`
  (4). ~0.7 MB per 1000 decisions (compressed).
- **Checkpoint refresh**: `--ckpt` is re-read every `--refresh-ckpt-every` s when its mtime changed (read into
  memory first, retried). **GPU sharing**: `--gpu-duty d` sleeps after each step so that net-forward time / wall
  ≈ d (forward time = `NetEval` wall time incl. transfers; measured duty logged). **Stop**: `DIR/STOP` (newer
  than the process start) or `--minutes`; the pending shard is written.
- **`DIR/worker.csv`** every `--log-every` s: games / hour, `decisions` (searched in the window),
  `decisions_total` (recorded, finished games), `visit_entropy` / `prior_entropy` (mean, nats), `agree_argmax`
  (search's top move = net's top move), `gpu_duty`, `ckpt_update`, `target_win`; per key action
  (`--key-actions`, default Seek Inspiration, Rocket Feathers, Gemstone Mimicry) on the `--decks` seat:
  `*_offered` (decisions where it was legal), `*_search` (played), `*_net_argmax` (the net's top move at the same
  decisions), `*_prior_mass`, `*_visit_mass`; and the pilot-audit indicators (`watch_games.pilot_metrics`) of
  the window's finished games for Slowking / Honchkrow / Crustle decks (`slowking_seek_per_game`, ...).
  `--log-games FILE` appends those games' decision logs (watch_games format). `--sims 0` is a baseline: the raw
  net plays both seats, only the counters are logged (no shards).

**Trainer** (`train.py`, additive; absent block = off, old behaviour identical):

```yaml
distill: {dir: runs/distill/vast_next, weight: 0.5, value_weight: 0.25, batch: 1024, max_age_min: 180, every: 1}
# optional: steps: 1 (distill steps per time), max_rows: 200000 (newest rows in RAM), q_mix: 0.0 (value target
# = (1-q_mix)·outcome + q_mix·search value), target_only: false (only the --decks seat's rows)
```

Every `every` PPO updates, after the PPO epochs, `steps` minibatches of `batch` rows are drawn uniformly from the
newest shards no older than `max_age_min` (file mtime), padded to the batch's max tok_len / n_actions, and one
eager optimizer step each is taken on `weight · CE(policy, visits) + value_weight · BCE(value, outcome)` (same
optimizer, current lr, grad clip `ppo.grad_clip`). It is a separate step, never part of `ppo.TrainGraphs` (CUDA
graphs) or a compiled PPO step, so those are untouched. train.csv gets `distill_ce`, `distill_kl` (CE minus the
targets' entropy), `distill_value`, `distill_samples` (rows in the buffer), `distill_age` (mean age of sampled
rows, min), `distill_shards`, `distill_s`; a resumed run's train.csv is rewritten once with the wider header.

Checks: `python -I py/tests/distill_check.py` (shard write / read / padding round trip on real observations,
visit splitting, pruning, ageing, and the distill CE / value loss falling when a tiny model trains on a fixed
shard). Laptop smoke: `configs/smoke_distill.yaml` (its header has the commands).

Laptop smoke (11 Nov 2026, RTX 3050 Ti shared with other GPU jobs, `vast_4090` checkpoint at update 2291,
`--decks` = the 57 international `decks/real/5*/*_Slowking.txt` lists, worker `sims 16 leaves 4 envs 24
--gpu-duty 0.5`, both seats searched, trainer `smoke_distill.yaml` for 10 min concurrently):

- worker: 220 games, 28.8k decisions recorded (0.7 MB per shard of ~1-4k rows); 3000 games/h alone, 350-1700
  games/h once the trainer shared the GPU; measured GPU duty 0.46-0.50 (target 0.5). Visit entropy 1.24 vs
  prior entropy 1.09 nats, search's top move = net's top move in 79% of decisions;
- trainer: 22 PPO updates (GPU contention: the card was at 3.9 / 4 GB with the other jobs), `distill_ce`
  1.93 → 1.60-1.70, `distill_kl` 0.78 → 0.41-0.47 while new shards kept arriving (buffer 4k → 25k rows);
- **Seek Inspiration** (Slowking seat): the search does **not** find the Slowking line at these budgets. Raw net
  (`--sims 0`, 512 games): Slowking evolved in 30% of games, Seek Inspiration legal 0.18 / game, used 0.086 /
  game. Search sims 16 (220 games): evolved 14%, legal 0.023 / game, used 0.009 / game (2 of 5 offers, the net's
  argmax picked it at the same 2). Sims 64 (`--search-seats deck`, only 15 games on the contended GPU): 1
  evolution, 0 offers. The search follows the value net, which does not credit the multi-turn set-up, so at
  16-64 simulations it plays the Mega Kangaskhan / Clefairy lines even harder than the sampled net. Distillation
  sharpens the policy toward what the search prefers; it does not by itself teach the engine — that needs
  a value net that sees the payoff (longer-horizon training, more simulations, or targeted exploration).

## RL trainer (`python/train/`)

PPO self-play over a league with a deck-conditioned entity transformer, warm-started by behaviour
cloning. Everything runs under `python -I` (the scripts add their own folder and the user
site-packages to `sys.path`). Rebuild `ptcg_py.pyd` first whenever the engine or `data/real_cards.json`
format changes (a stale `.pyd` fails with `cards json: missing field ...`).

| File | What it is |
|---|---|
| `model.py` | `PTCGNet`: token embeddings (kind-specific categorical tables summed with `embedding_bag`; card fields use a shared card vector = learned id + name embedding + MLP of the `card_table()` features), pre-LN transformer trunk over all tokens (the DECKLIST tokens make it deck-conditioned), action tokens embedded the same way + the trunk outputs at their source / target token indices (fields 8, 9) + the GAME token, one cross-attention block over the state, MLP score, masked softmax. Heads: value (logit of P(actor wins)), opponent's next action (verb + source card), opponent's hidden hand (card distribution), opponent's decklist (card distribution); card-valued heads are tied to the card vectors. |
| `ppo.py` | `Runner`: vectorised rollouts (one acting row per env per step), snapshot-seat rows re-scored by the snapshot net, Rust bots inside `step()`. Zero-sum GAE with γ = 1 (values are from the acting seat's view, so `V_opp = 1 - V` and the TD error flips sign between seats). `update()`: clipped PPO (or BC) + entropy + value BCE + aux losses, bf16 autocast, grad clip, KL early stop; length-sorted minibatches, the whole train step replayed as a CUDA graph (`TrainGraphs`), snapshot-seat forwards as graphs too (`InferGraphs`); see "Throughput" below. Big rollout arrays (~14 KB per decision) live on the GPU (`ppo.buffer: gpu`, 350 MB at 768 × 32) or in pinned host RAM (`buffer: host`). |
| `league.py` | Opponent per env, re-drawn when its game ends: self-play, past snapshots by PFSP (`(1 - p)^2` on a decayed win rate, so the ones it loses to come up most), Rust bots (`heuristic`, `greedy:1`, `random`) at low weight. Snapshot every N updates, at most `max_snapshots` kept (in the checkpoint, fp16), all of them as nets on the GPU (`max_gpu_nets`, default `max_snapshots`, ~17 MB each). |
| `warmstart.py` | Behaviour cloning. The teacher is `bc.teacher`. The default is `greedy:2`; it can also be any Rust bot kind, imitated through `teacher_actions()`, or `scripted` for `envutil.Teacher`, the old Python priority policy over action tokens (34% vs heuristic, 70% vs random; uniform play: 13% / 52%). Training uses teacher self-play plus teacher vs the `bc.bots`. The value and aux heads train too. |
| `evaluate.py` | Win rate vs Rust bots, both seats (half the envs each), real decks, 95% Wilson intervals, the first `ceil(games / envs)` games of each env (no short-game bias). `--player teacher|uniform|bot:<kind>` for baselines. `--adjudicate-turn T` adjudicates games still running at turn T. |
| `train.py` | CLI: YAML/JSON config merged over defaults, `--set a.b=v` overrides, BC stage then PPO, LR warm-up + cosine, entropy decay, periodic eval, `train.csv` / `eval.csv`, checkpoints `latest.pt` + `prev.pt` + `best.pt` (by heuristic win rate) only, auto-resume, Ctrl-C finishes the update and saves. |
| `exploit.py` | Exploiter process (main exploiter vs a frozen main checkpoint, or league exploiter with PFSP); writes exploiter snapshots the main's league adopts. See "Exploiters". |
| `diag.py` | Head-to-head match statistics (prizes, deck-outs, bench, verbs, decks, loss types) for exploiter-vs-main next to main-vs-main. |
| `envutil.py` | Path set-up, env factory, obs → torch (cut to the batch's max `tok_len` / `n_actions`), teacher, hidden-card label extraction, Wilson interval. |

The hidden-card labels come from `hidden_labels()`: the opponent's true current hand and its decklist
(`ppo.deck_target: remaining` predicts its deck + Prizes instead). They are used in every game,
including games against bots, and only as loss targets. Against Rust bots, the next-action label is
still masked out. `leak_check()`
on the training config (T = 112, A = 64, half the envs vs heuristic) reported 0 changed observations.

```bash
python -I py/python/train/train.py --config py/python/train/configs/smoke.yaml --fresh   # ~30 min
python -I py/python/train/train.py --config py/python/train/configs/long.yaml            # resumes runs/long
python -I py/python/train/evaluate.py --ckpt py/python/train/runs/long/best.pt --opponents heuristic greedy:2 mcts:200 --games 400
python -I py/python/train/evaluate.py --player teacher --opponents heuristic random
```

Configs: `smoke.yaml` (2.1M params, d = 128 × 3 layers, 512 envs × 32 steps, BC 6 min, PPO 20 min);
`long.yaml` (4.2M params, d = 192 × 4 layers, 768 envs × 32, BC 20 min, 20k PPO updates, snapshot
every 25, eval every 100 vs heuristic / random / greedy:1). Run outputs go to
`python/train/runs/<name>/` (git-ignored; a checkpoint is ~25–60 MB, three are kept).

### Exploiters (`exploit.py`, `diag.py`)

AlphaStar-style exploiters run as a **separate process** next to the main run and talk to it only
through files, so the main never has to stop for them:

```
main (train.py)  --writes-->  runs/long/latest.pt  --read by-->  exploit.py (frozen copy of the main)
main's league    <--scans---  league.exploiters.dir/*.pt  <--writes--  exploit.py (one file per generation)
```

- **Main exploiter** (`mode: main`, default): same architecture as the main (read from the target
  checkpoint's `cfg`), initialised from the main's current weights (`init: main`; `scratch` = random),
  PPO **only** against a frozen copy of the main (both seats, sampled). A generation ends when the
  win rate over the last `gen.window` games reaches `gen.win` (0.7), after `gen.max_updates`, or when
  the main on disk is `gen.main_every` updates newer than the frozen copy. Then: a diagnostic match
  report, the snapshot `<out_dir>/<name>_g<gen>.pt` (`{"model": fp16 state_dict, "meta": {gen, wr, lo,
  hi, games, main_update, ...}}`, written atomically, only if `wr >= gen.save_min`), the main is
  re-read from `target` and the exploiter reset.
- **League exploiter** (`mode: league`): the same loop, but its opponents are the frozen main, the
  main checkpoint's own league snapshots and every exploiter in `out_dir`, by PFSP
  (`league: {main, snapshots, exploiters, pfsp_pow}` weights).
- **Main side** (`league.exploiters` in the train config, off by default: `weight: 0`):
  `{dir, weight, refresh, max, pfsp_pow}`. Every `refresh` updates `League.refresh_exploiters()`
  loads new files from `dir` (relative to `py/python/train` or absolute; files with another
  architecture are skipped). A new game picks the exploiter category with probability `weight`
  (relative to `self` / `snapshots` / `bots`) and then an exploiter by PFSP (`(1 - p)^pfsp_pow + 0.02`
  on the main's decayed win rate vs it), label `exp:<id>`, column `wr_exp` in `train.csv`. The
  checkpoint stores only which file is which id; weights are re-read from `dir` on resume. With no
  exploiter loaded the sampling is the old code path exactly (same RNG draws), so existing configs
  behave identically.
- **Diagnostics** (`diag.py`): `play_match(a, b)` plays two nets against each other and records per
  game, from both seats' observations: turns, prizes taken, deck left at the end, mean hand size,
  mean Pokémon in play, decisions per verb (attack, end_turn, retreat, trainer, ability, evolve,
  attach, ...), who went first, both decks, and how the loser lost (deckout / prizes / no_pokemon /
  turn_limit / other). `compare()` prints exploiter-vs-main next to main-vs-main (the baseline for
  the same frozen main), plus the exploiter's win rate by its deck and by the main's deck. exploit.py
  writes it at every generation end and at exit (`runs/<name>/diag_*.txt`, `diag.jsonl`), plus the
  exploiter's win rate vs the `diag.bots`. Standalone:
  `python -I py/python/train/diag.py --a runs/<exploiter>/latest.pt --b runs/long/latest.pt`.

`exploit.csv` logs per update the games vs the frozen main and the win rate of the update and of the
window with 95% Wilson intervals.

```bash
# exploiter process (any time, next to a running main; reads runs/long/latest.pt, writes runs/exploiters/long/)
python -I py/python/train/exploit.py --config py/python/train/configs/exploit.yaml
# league exploiter
python -I py/python/train/exploit.py --config py/python/train/configs/exploit.yaml --set name=lexploit mode=league
# main: enable adoption (needs a restart of train.py with this code; it resumes from latest.pt)
python -I py/python/train/train.py --config py/python/train/configs/long.yaml --set league.exploiters.weight=0.15
```

A main started **before** this code has no `league.exploiters` support: exploiter files pile up in
`dir` and are adopted once the main is restarted with this train.py / league.py (resume is safe: old
checkpoints load, the new keys default off). After that, new exploiters are picked up live.

### Targeted training: focus decks, adaptive bots, archetype exploiters, behaviour metrics

Added for `configs/vast_next.yaml` after the pilot audit (`decks/meta_check/pilot_audit.md`). Every key is off
when absent, so older configs and checkpoints behave and load exactly as before.

- **Focus decks** (`env.deck_weights: {pattern: weight}`, `envutil.apply_deck_weights`): a deck whose repo-relative
  path or basename matches an fnmatch pattern (`"*Crustle*"`, `"decks/real/jp*/*"`; a pattern without wildcards
  matches as a basename substring) is listed `round(weight)` times in the dealing list (highest matching weight;
  0 drops a deck). Both seats draw from that list, so both seats see it more often. The bot evals in `eval.csv`
  ignore the weights (`eval.deck_weights: true` to apply them), so they stay comparable across runs.
- **Adaptive bot shares** (`league.adaptive_bots: {pow: 2, floor: 0.02, ref: 0.5, to_self: null}`): each bot's
  weight is scaled by `min(1, ((1 - p) / (1 - ref))^pow)`, where p is the learner's decayed win rate against it.
  A bot keeps its full weight while the learner wins at most `ref` of the games against it, and is never pushed
  below `floor` (an absolute share of new games, capped at the bot's own base share). The freed weight goes to
  self-play and snapshots in proportion to their weights (`to_self` fixes the self-play fraction). `train.csv`
  then also has `wr_<bot>` for every league bot and the live shares (`share_self`, `share_snap`, `share_exp`,
  `share_<bot>`).
- **Archetype exploiters** (`exploit.py`, `decks: {seat, include, tag}`): `ppo.Dealer` plans each game's opponent
  **and** decks ahead through the env's match queue (`ptcg_py.schedule`; `deck_ids` / `match_ids` say who got what).
  - `seat: exploiter`: the exploiter's seat always gets a deck matching `include`, and the frozen main plays from
    the whole pool. Example: `exploit_next_crustle.yaml` makes the exploiter learn to wall the main with Crustle.
  - `seat: main`: the frozen main's seat is restricted instead. Example: `exploit_next_pilot.yaml` makes the main
    pilot Slowking, Honchkrow or Mewtwo, and the exploiter learns to punish that.
  - Each snapshot carries the rule in `meta.deck_rule`. A main with `league.deck_rules: true` deals its games
    against that exploiter the same way: the Crustle exploiter is on Crustle, and the main pilots the engine decks
    against the pilot exploiter. `league.deck_rule_tags` adds `wr_exp_<tag>` columns.
  - `gen.min_updates` stops a generation from ending before that many updates. Without it, a Crustle exploiter
    that starts at ~80% would end at once.
  - Without a dealer (the default) games keep the old random deal. A game that starts while the queue is empty
    falls back to that deal (`Dealer.fallback` counts these; it was 0 in the checks).
- **Behaviour metrics** (`eval.behaviour: {games, envs, every, matchups}`, `behaviour.py`): at each eval the
  learner plays both seats of a few fixed matchups. `watch_games.play_logged` logs the games and
  `watch_games.pilot_metrics` counts the pilot-audit indicators. Results go to `runs/<name>/behaviour.csv`:
  - `crustle_ex_attacks_wasted`: ex attacks into an Active Crustle as a share of the opponent's ex attacks.
    The audit measured 62 / 108.
  - `crustle_boss_on_crustle`: share of Boss's Orders that targeted Crustle.
  - `slowking_seek_per_game`: Seek Inspiration uses per game, plus how often it was offered.
  - `slowking_engine_discards_per_game`: Slowking and Slowpoke discarded per game.
  - `honchkrow_rf_*`: Rocket Feathers sizing (discards per use into ex and non-ex targets, short swings into an
    ex, overkill on small targets).
  - `honchkrow_mimicry_rate`: Gemstone Mimicry used / offered. The audit measured 3 / 29.
  - `*_win` for each matchup.

  The same numbers come from a saved log with
  `python -I py/python/deckbuild/watch_games.py --metrics crustle --from-log FILE.jsonl.gz`.

Checks: `python -I py/tests/next_run_check.py` (adaptive shares with fake records, deal counts under the weights,
Dealer rules for both seats and for main-side exploiters; ~15 s, no GPU).

Several exploiters on one GPU are just several `exploit.py` processes with distinct `name`s and the same
`out_dir`. Each needs ~3-4 GB at 384 envs and minibatch 512. Give each its own `RAYON_NUM_THREADS`, because by
default every process sizes its env pool to all cores. `tools/vast/start_next.sh` does this. By hand:

```bash
for c in main crustle pilot; do
  RAYON_NUM_THREADS=4 OMP_NUM_THREADS=2 nohup python -I py/python/train/exploit.py \
    --config py/python/train/configs/exploit_next_$c.yaml >> py/python/train/runs/nx_$c.log 2>&1 &
done
```

### Restarts (Go-Explore) and lambda

Two general aids for multi-turn plans (a set-up whose payoff comes turns later). Neither is deck-specific and
neither changes the reward. Both are off by default, so existing configs and checkpoints behave exactly as before
(`equiv_check.py --probe` IDENTICAL against the build without them).

**Bindings** (`py/src/restart.rs`, additive):

```python
snaps = env.snapshot(envs)                       # list[bytes]: full game (both seats' hidden cards) + deck ids
ok = env.restore(envs, snaps, seed=0, redeal=True)   # list[bool]: start a NEW game in each env from a snapshot
f = env.cell_features(envs=None)                 # int32 (n, 18): generic features from the acting seat's view
```

- `snapshot` is read-only. The bytes hold a header (magic, version, `size_of::<Game>()`, deck ids, a fingerprint
  of each decklist, an FNV checksum) and the raw `Game` (a fixed-size Copy struct, ~4.3 KB). They are valid only
  for the same build. Size, version and checksum are checked, and anything else raises ValueError. Keep them
  in-process. Do not ship them between builds.
- `restore` treats the snapshot as a fresh game. The env's current game is discarded with no result (no done or
  reward is ever reported for it). Results pending since the last `step()` are dropped, as are recorded bot moves
  of the discarded game. The decision counter resets, and the match id becomes -1, so a Dealer plan is never
  matched to it. The decks are the snapshot's. Bot seats then play up to the next learner decision, and `step()`
  reports the game's end like any other. Call it right after a `step()` that reported done for that env, before
  the next `observe()`. The Runner does this.
  - `redeal=True` handles the cards hidden from both seats. For each player, it permutes the deck and Prize
    positions that NEITHER seat knows (the complement of `fixed_hidden(q, q) | fixed_hidden(1-q, q)`) among
    themselves with `mix(seed, env)`, and it re-seeds the game RNG. The continuation is therefore not a replay.
  - Hands, known deck tops and bottoms, peeked or looked-at cards, face-up Prizes and all public zones stay
    exact. Cards never change owner or leave hand, deck or Prizes, so counts are conserved. Both seats'
    observations are unchanged, because this is a subset of what `leak_check`'s `determinize` permutes.
  - The return value is False (and the env is left untouched) when the deck ids no longer name the same lists
    (after `set_decks`).
- `cell_features` columns:
  - 0 own deck id, 1 opponent deck id, 2 turn.
  - 3 / 4 Prizes left (own / opponent).
  - 5 / 6 / 7 own Basic / Stage 1 / Stage 2 in play, 8 own attached Energy cards.
  - 9 / 10 / 11 own hand / deck / discard.
  - 12 opponent in play, 13 of them evolved, 14 Energy on them, 15 opponent hand size.
  - 16 acting seat, 17 phase.

`py/tests/restart_check.py` checks the following (all OK, ~20 s):
- The round trip is exact: observe, hidden_labels, legal actions and cell features are all identical.
- A re-dealt restore into other envs leaves the acting seat's observation and legal actions identical. Cards are
  conserved, and Prizes are re-dealt.
- The same seed gives the same deal.
- `leak_check` is 0 after restores and during 1500 steps of play with 804 restores mixed in. All restored games
  finished.
- Corrupt bytes, repeated envs and a changed deck list are rejected.

**Archive and Runner** (`train/restarts.py`). Enable it with a top-level config block (or `--set restarts.prob=0.15`):

```yaml
restarts: {prob: 0.15, archive: 20000, min_turn: 2, descriptor: generic, weight_rare: 1.0, weight_surprise: 1.0}
# optional: capture: 8 (snapshots per rollout step), count_sample: 512 (envs whose cells are counted per step),
#           per_cell: 4, min_size: 64, refresh: 8, max_visits: 1000000
```

- **Visits.** Every rollout step, the positions of `count_sample` random envs (all envs when there are fewer)
  are mapped to cells, and each cell's visit count n_c goes up. `descriptor: generic` builds the cell from:
  - the own deck (a canonical list index: `deck_weights` repeats are merged)
  - the own turn number (capped at 12)
  - the Prize difference (clipped to ±3)
  - own Basic / Stage 1 / Stage 2 in play (each capped at 3)
  - an attached-Energy bucket and a hand-size bucket
  - the opponent's evolved Pokémon (capped at 2)

  `descriptor: nodeck` drops the deck.
- **Captures.** Per step, `capture` learner rows at turn >= `min_turn` are snapshotted (zlib, ~1 KB). They are
  drawn with probability ∝ 1/sqrt(n_c), along with the learner's value v at that point.
- **Archiving.** When a capture's game ends, its surprise |z - v| is computed (z = the owner's outcome), and the
  capture enters the archive. Each cell holds at most `per_cell` entries, and the archive at most `archive`
  entries in total. Over the cap, the least surprising entry of the most crowded cell goes.
- **Restarts.**
  - Each finished learner game restarts with probability `prob` once the archive holds `min_size` entries.
  - A cell is drawn with weight `weight_rare * r/mean(r) + weight_surprise * s/mean(s) + 0.05`, where r = 1/sqrt(n_c)
    and s is the mean surprise of the cell's entries. An entry of that cell is then drawn ∝ 0.1 + surprise.
  - The learner takes the snapshot owner's seat (the seat that was acting). The league opponent takes the other
    seat, and self-play stays self-play.
  - Opponents with a deck rule (exploiters through the Dealer) are never restarted.
  - PPO treats a restored game like any other episode, with GAE from its first decision.
- **Logging.** `train.csv` gains `restart_frac` (restored / finished games), `archive_size`, `cells` (cells with
  entries), `cells_seen` and `mean_surprise`.
- **Not persisted.** The archive is not saved in checkpoints; it refills within minutes after a resume.

**Lambda.** `ppo.lam` is the GAE lambda. gamma is fixed at 1: the value is P(actor wins) in a zero-sum game, so
there is no separate discount. `ppo.lam_schedule: {start, end, updates, from: 0}` ramps lambda linearly from
`start` at update `from` to `end` at update `from + updates`. When set, train.csv has a `lam` column.
`vast_next2.yaml` uses `lam: 0.98` (was 0.95). The weight of a TD error k decisions later grows from 0.95^k to
0.98^k (k = 20: 0.36 -> 0.67), so set-up moves get credit for a payoff a turn or two later. Advantages are still
cut at the rollout end (32 decisions per env), where the value bootstraps.

**Laptop smoke** (11 Nov 2026, RTX 3050 Ti; `configs/smoke_restarts.yaml` with `bc.minutes=0 ppo_minutes=4`,
prob 0.3, lam 0.95 -> 0.985 over 40 updates, 256 envs). 37 updates ran with no crash.

| | update 10 | update 20 | update 37 |
|---|---|---|---|
| archive entries / cells with entries | 1288 / 1232 | 2982 / 2846 | 6044 / 5753 |
| cells seen | 32k | 60k | 108k |
| restart_frac (per update: 0.19-0.41) | | | |
| mean_surprise | 0.475 | 0.447 | 0.391 |
| value loss / explained variance | 0.683 / 0.17 | 0.651 / 0.42 | 0.579 / 0.66 |
| lam | 0.958 | 0.967 | 0.982 |

- Value loss fell steadily through the ramp to lam 0.98 (no spikes; kl 0.002-0.013).
- Restored games finish like the others (`restart_check.py`: 804 / 804). Their results feed the league records
  as usual.
- Speed: ~1850-2100 sps uncontended (updates 2-20), the same range as without restarts.
  - The archive's CPU cost is ~2 ms per rollout step at 256 envs (visit counting + 8 snapshots + restores,
    measured standalone with up to 7k entries / 127k cells), about 4-5% of collect time.
  - At 4096 envs the hooks measured ~6-7 ms per step, against 5.5-6 ms for `env.step` with random actions,
    on the loaded laptop. Visit counting looks at `count_sample` (512) random envs per step. Before this sampling
    it cost 17.5 ms per step.
  - The later sps figures and the A/B baseline were disturbed by another job on the same GPU and RAM.

### Throughput (8 Nov 2026, RTX 3050 Ti Laptop)

Profiling showed the PPO/BC update dominating (~25 of ~31 s per 768 × 32 round), at ~1000 small
kernels per 256-row minibatch: launch-bound eager on Windows (~100 ms per minibatch with ~65 ms of
GPU work), and worse when other jobs load the CPU. `torch.compile` is unavailable (no triton on
Windows). What changed, all on by default (`ppo.*` keys):

| Change | Knob | Effect (measured) |
|---|---|---|
| Whole train step (fwd, losses, bwd, clip, fused AdamW) as a CUDA graph per (T, A) bucket | `cuda_graphs: true` | train step 467–596 → 322 us/sample (unsorted minibatches) |
| Minibatches sorted by token count within groups of 8 minibatches, T padded to a multiple of 8 | `sort_chunk: 8`, `t_quantum: 8` | with graphs 322 → 219 us/sample (mean `tok_len` is ~60% of a random minibatch's max) |
| Rollout arrays on the GPU, minibatches gathered on the device, next minibatch gathered before the KL-stop sync | `buffer: gpu` | no host gather / pageable copies; +350 MB VRAM |
| Snapshot-seat forwards (a few dozen rows per snapshot per step) as CUDA graphs on one scratch net | (with `cuda_graphs`) | 11.5 → 5.1 ms per call |
| All league snapshots kept on the GPU (was an LRU of 3 with up to 8 snapshots: deepcopy + load every step) | `league.max_gpu_nets` | old code at 8 snapshots: collect 27–34 s per round instead of 5 s |
| No host syncs in the rollout loop (snapshot rows planned in numpy, no `.item()` in trimming) | – | small |
| 1 PPO epoch per rollout instead of 2 | `ppo.epochs: 1` | halves the update; learning per wall-clock below |

The full-batch rollout forward (768 rows) stays eager: it is GPU-bound (65 ms) and a graph padded to
a T bucket measured ~10% slower; splitting it by length did not help either. Larger minibatches do
not fit: 512 rows peak at ~2.5 GB of activations and spill out of the 4 GB card (12 s per step), so
`minibatch` stays 256 and the speed-up comes from graphs + less padding instead. The attention is
now `F.scaled_dot_product_attention` on the same `nn.MultiheadAttention` / `TransformerEncoder`
weights (bit-identical in fp32; checkpoints load unchanged), so one code path is graph-capturable.

Sustained, the GPU runs at its thermal limit (85–88 °C, SM clock 1.2–1.8 GHz instead of 2.1), so a
graphed minibatch takes ~55 ms in a short benchmark but ~100 ms over a full update. The measurements
on this day were also taken next to other jobs (CPU at 80–97%, < 1 GB RAM free), which mainly slows
the eager (old) code.

Learning at equal wall-clock (same BC checkpoint: 21 BC updates, 46.1% vs heuristic / 35.4% vs
greedy:1 over 2048 games each; then PPO with update budgets equal to ~15 min on a quiet machine:
old trainer 29 updates at ~31.5 s, tuned with 1 epoch 78 updates; 1024 games per row, 95% Wilson):

| PPO stage | vs heuristic | vs greedy:1 |
|---|---|---|
| tuned, epochs 1, 78 updates | 54.6% [51.5, 57.6] | 50.9% [47.8, 53.9] |
| old trainer, epochs 2, 29 updates | 48.7% [45.6, 51.7] | 43.1% [40.1, 46.2] |

`leak_check()` on the training config still reports 0 (bindings unchanged).

### Smoke run (8 Nov 2026, RTX 3050 Ti Laptop, shared with other GPU/CPU jobs)

`smoke.yaml`, 26.9 min wall, 434k env-steps (BC 28 updates / 229k steps, PPO 25 updates / 205k steps).
Win rates over 256 games, both seats, real decks (95% Wilson):

| | vs heuristic | vs random |
|---|---|---|
| random init | 13.7% [10.0, 18.4] | 46.1% [40.1, 52.2] |
| after BC (6 min) | 32.0% [26.6, 38.0] | 69.9% [64.0, 75.2] |
| after PPO (20 min) | 33.0% [27.5, 39.0] | 79.7% [74.3, 84.2] |

Throughput: 900–1,000 env-steps/s in the BC stage and 150–470 in PPO. The machine was shared with
another training run: VRAM was 3.6–3.9 GB used in total, the GPU sat at 100%, and CPU load was
60–95%. The trainer's own peak was 0.71 GB allocated. `env.step` + `observe` took under 5% of
the time. The update is bound by kernel launches (~900 launches per minibatch). On an idle GPU,
collection measured ~7k env-steps/s at 512 envs (70 ms per step) and a 256-row train minibatch
took ~45 ms of GPU time.

The same final checkpoint scored 28.1% [21.1, 36.5] against `greedy:2` and 34.4% [26.7, 43.0]
against `mcts:100` (128 games each). The scripted teacher alone scores 34% vs heuristic and 70% vs
random, so PPO has already passed it against random but not yet against the bots. That needs the
long run.

### BC teacher comparison (8 Nov 2026, `smoke.yaml`, 6 min of BC each, no PPO)

Each run used 256 envs, half teacher self-play and half vs heuristic, from a fresh 2.1M-parameter net.
Win rates are against the Rust heuristic, from 512 games of the BC net per row (both seats; two
256-game evals pooled, 95% Wilson). Imitation accuracy is the BC argmax agreement with the teacher on
training rows at the end of the run.

| Teacher (`bc.teacher`) | Teacher alone vs heuristic | BC updates / env steps | Imitation acc. | BC net vs heuristic |
|---|---|---|---|---|
| `scripted` (old) | 34% | 40 / 328k | 0.75 | 26.4% [22.7, 30.3] |
| `heuristic` | ~50% | 42 / 344k | 0.83 | **42.3% [38.1, 46.6]** |
| `greedy:2` | 62.5% [56.4, 68.2] | 37 / 303k | 0.55 | 24.9% [21.4, 28.8] |
| `mcts:50` | 46.1% [37.7, 54.7] (128 games) | 10 / 82k | 0.38 | 16.1% [13.1, 19.5] |

The search teachers are strong but noisy. On rows with more than one legal action, two calls of
`teacher_actions` with different seeds agree 89% of the time for heuristic, 61% for greedy:1, 58% for
greedy:2 and 41% for mcts:50. Many of their choices are near-ties between equivalent orderings.
mcts:50 also costs ~0.7 s per step. A short BC run therefore copies the heuristic best, and
`smoke.yaml` uses `bc.teacher: heuristic`. The default (`train.py`) is `greedy:2`, for longer runs.
Cloning the search bots better would take soft targets (several `teacher_actions` seeds averaged
into a distribution) or more data.

## Running on vast.ai

Everything for a rented Linux GPU box is in `tools/vast/`; nothing there rents or logs in for you.
The box needs only this repo: the card pool, the decks and the bindings are rebuilt there.

| File | Runs on | What it does |
|---|---|---|
| `pack.sh` | your PC | Tarball of `HEAD` with LF line endings (there is no git remote, so this replaces `git clone`). **Commit first**: uncommitted edits are left out, with a warning. `PACK_DATA=1` also adds the generated `data/real_cards.json` + `decks/real/`. |
| `setup.sh` | the box | Idempotent; safe to rerun after every upload. apt packages (build tools, tmux, rsync) if missing, rustup (minimal stable) if missing, torch only if the image lacks it, `requirements.txt` (numpy, pyyaml), `tools/build_pool.py` (only when its inputs are newer), the bindings (`cargo build --release` in `py/`, `libptcg_py.so` copied to `py/ptcg_py.abi3.so`, which `import ptcg_py` finds on Linux the way it finds `ptcg_py.pyd` on Windows), then self-tests: `cargo test --release` of the engine, random play + `leak_check` (self-play and vs heuristic), `py/tests/extras_check.py`, `py/tests/equiv_check.py --probe` digests (compared with `tools/vast/equiv_ref.json` if present), and a ~1.5 min smoke train (`runs/vast_selftest`). Logs go to `tools/vast/logs/`. Knobs: `SKIP_TESTS=1`, `SKIP_CARGO_TEST=1`, `SKIP_SMOKE=1`, `JOBS=N`, `PYTHON=...`, `TORCH_INDEX_URL=...`. |
| `threads.sh` | (sourced) | Usable cores = min(`nproc`, cgroup CPU quota). Sets `RAYON_NUM_THREADS` to that (the env pool: `env.threads: 0`) and `OMP_NUM_THREADS` to cores / 8 (2–8) with a GPU, cores / 2 without one. |
| `run.sh` | the box | `start [config] [train.py args]` in a tmux session `ptcg` (nohup if no tmux), appending to `runs/<name>/stdout.log`. The trainer resumes `runs/<name>/latest.pt` by itself, so after a reboot or a crash just `start` again. `status` (log tail, `eval.csv`, checkpoints, GPU), `attach`, `stop` (Ctrl-C: the update finishes, then `latest.pt` is saved). |
| `sync.sh` | your PC | `pull HOST PORT [runs...]`: logs, CSVs, `config.json`, `latest.pt`, `best.pt` into `py/python/train/runs/<name>/` (rsync if present, else scp; Git Bash has no rsync). `push-ckpt HOST PORT file.pt RUN`: uploads a checkpoint as `runs/RUN/latest.pt`, refusing to overwrite one. |

Configs: `vast_4090.yaml` (24–32 GB cards: 4096 envs, minibatch 2048, lr 7e-4) and `vast_h100.yaml` (80 GB:
8192 envs, minibatch 4096, lr 1e-3). Both keep `long.yaml`'s 4.17M-parameter net and T / A, so a `long`
checkpoint resumes in them. The learning rate is scaled by sqrt(minibatch / 256). Each file has a commented
~20M-parameter model line; that one needs a fresh run. These are untuned starting points: look at `sps`
and `vram_mb` in `train.csv` after the first few updates.

### Picking an instance

- **GPU**: RTX 4090, 5090, L40S or A6000 → `vast_4090.yaml`; H100 / A100-80GB → `vast_h100.yaml`. The 4.2M net
  is small, so an H100 is mostly worth it only for the ~20M model or 8192 envs.
- **CPU matters as much as the GPU**: every env step and every Rust bot move (`heuristic`, `greedy:1` in the
  league, the BC teacher, eval) runs on the CPU pool. Take **≥ 32 vCPU** (≥ 48 for 8192 envs), and check the
  offer's effective core count, not the host's. **RAM ≥ 32 GB**.
- **Disk ≥ 30 GB** (image ~10–15 GB, Rust target dirs ~3 GB, checkpoints ~90 MB each, three kept per run).
- Image: a PyTorch template (e.g. `pytorch/pytorch:*-cuda12.*` or vast's PyTorch image), launch mode **SSH**.
  An interruptible instance is fine: the run checkpoints every `ckpt_every` updates and resumes.
- Cost, rough estimates for late 2026 on-demand (check the live offers): 4090 ~$0.30–0.60/h, 5090
  ~$0.50–0.90/h, L40S ~$0.50–1.00/h, H100 ~$1.50–2.50/h, plus disk while the instance exists. A day on a
  4090 is about $8–15. Bound a run with `--set ppo_minutes=N` if needed.

### Commands

On your PC (Git Bash), in the main checkout. HOST and PORT come from the instance's "Connect" button
(`ssh -p PORT root@HOST`); add your SSH public key in the vast account settings first.

```bash
git add -A && git commit -m "..."                     # pack.sh ships HEAD only
bash tools/vast/pack.sh                                 # -> ../ptcg-vast.tar.gz
scp -P PORT ../ptcg-vast.tar.gz root@HOST:/workspace/
ssh -p PORT root@HOST 'cd /workspace && tar xzf ptcg-vast.tar.gz && bash PokemonTCG/tools/vast/setup.sh'
# optional: continue the local long run (update 100) instead of starting with BC
bash tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/long/latest.pt vast_4090
```

On the box (`ssh -p PORT root@HOST`):

```bash
cd /workspace/PokemonTCG
bash tools/vast/run.sh start py/python/train/configs/vast_4090.yaml
bash tools/vast/run.sh status          # any time; or: tail -f py/python/train/runs/vast_4090/stdout.log
bash tools/vast/run.sh stop            # saves latest.pt
```

Back on your PC, as often as you like (the box keeps running) and before destroying it:

```bash
bash tools/vast/sync.sh pull HOST PORT                  # -> py/python/train/runs/vast_4090/
python -I py/python/train/evaluate.py --ckpt py/python/train/runs/vast_4090/best.pt --opponents heuristic greedy:2 --games 400
```

To update the code, commit, `pack.sh`, `scp` and run `setup.sh` again (unpacking over the old tree keeps `runs/`).
Then `run.sh stop` and `run.sh start` with the same config: it resumes.

**Stop billing.** Pull the runs first, then **destroy** the instance in the vast console (Instances → trash
icon). *Stopping* it only pauses the GPU charge: its disk keeps billing until it is destroyed, and a stopped
instance's GPU can be taken by someone else.

### Next run (`vast_next`)

`configs/vast_next.yaml` continues the vast_4090 run. It uses the same net, optimiser state and LR schedule
(`ppo_updates: 5000`), with three changes:

- **Meta-weighted deal:** `env.deck_weights` points at `configs/meta_weights.json`, written by
  `python -I tools/meta_weights.py` (rerun it after every fetch + `build_pool.py`). Each archetype is dealt in
  proportion to its current share, mixed from three sources:
  - 40% Limitless online entry shares (`decks/limitless_online/meta.json`, full fields, from
    `tools/fetch_limitless_online.py`);
  - 40% Japanese City League top-8 shares (`decks/limitless_jp/meta.json`);
  - 20% the published cuts of the 8 newest international events.

  Crustle-type decks (Crustle and Mega Kangaskhan Crustle) get x2 because the bot misplays against them, Slowking
  x1.3, and Honchkrow / Mewtwo stay at their small meta share. Every list keeps one slot, which is 15% of the deal,
  so the bot still sees everything. One list gets at most 40 copies, so Mega Rayquaza, which has only 2 lists in
  the pool, is under-dealt rather than over-fitted. Archetypes with no list in `decks/real` are listed and
  dropped. With the 10 Nov 2026 data the deal is:
  - Dragapult 18%;
  - Basic Box, Alakazam Dudunsparce and Slowking about 5% each;
  - N's Zoroark and the Dragapult Blaziken / Dudunsparce / Dusknoir variants about 4% each;
  - all Crustle-type 5.5%;
  - Honchkrow 1.4% and Mewtwo 0.5%.

  The exploiter configs use the same file. `day.sh` refetches both and rebuilds the file at the start of a day.
- **Adaptive bot shares.**
- **Exploiters:** the main exploiter plus the Crustle and pilot exploiters, run with `league.deck_rules`, and
  behaviour metrics at every eval.

The target box is 1x RTX 5090 (32 GB) with 16–32 vCPU, at least 32 GB RAM and at least 40 GB disk. The work is
GPU-bound: the last run used about 10 of 64 cores.

**On your PC:**

```bash
git add -A && git commit -m "..."
PACK_DATA=1 bash tools/vast/pack.sh                      # ships data/real_cards.json + decks/real (1515 lists incl. jp*)
scp -P PORT ../ptcg-vast.tar.gz root@HOST:/workspace/
ssh -p PORT root@HOST 'cd /workspace && tar xzf ptcg-vast.tar.gz && SKIP_SMOKE=1 bash PokemonTCG/tools/vast/setup.sh'
bash tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/vast_4090/latest.pt vast_next   # the resume point
```

**On the box:**

```bash
cd /workspace/PokemonTCG
bash tools/vast/start_next.sh 23.5     # trainer + 3 exploiters + watchdog + autostop (stops the instance after 23.5 h)
bash tools/vast/start_next.sh status   # or: tail -f py/python/train/runs/vast_next/stdout.log
```

If you reuse the box that ran vast_4090, `start_next.sh` copies `runs/vast_4090/latest.pt` itself when
`runs/vast_next/latest.pt` is missing. Set `RESUME_FROM=path.pt` to resume from another file. To keep the old
exploiters in the league, copy `runs/exploiters/vast_4090/*.pt` into `runs/exploiters/vast_next/` before the
start. The checkpoint still lists them, so they reload under their old ids.

**What to watch:**

| File | Columns |
|---|---|
| `train.csv` | `share_*` (the bots fall toward 2% each as the learner beats them); `wr_exp_main`, `wr_exp_crustle`, `wr_exp_pilot` |
| `behaviour.csv` | `crustle_ex_attacks_wasted` (should fall from ~0.6), `slowking_seek_per_game` (should rise from 0), `honchkrow_mimicry_rate`, `honchkrow_rf_ex_short` |
| exploiter logs | `runs/nx_*/exploit.csv` |
| exploiter snapshots | `runs/exploiters/vast_next/` |

**If something goes wrong:**

- **Out of GPU memory:** the main alone peaked at 10.6 GB. Expect about 25 GB in total. If the card runs out, run
  the exploiters with `ppo.minibatch: 256`, or start with `NO_EXPLOITERS=1` and add exploiters one at a time with
  `start_next.sh exploiter CFG`.
- **`torch.compile`:** not tried, because it cannot be tested on the Windows laptop. The rollout already replays
  CUDA graphs, so the PPO update is the only candidate. Try it on a short separate run before relying on it.

**Tested (8 Nov 2026)** in an `ubuntu:22.04` Docker container (4 CPUs, 3.5 GB, CPU-only torch 2.14, no
GPU). Covered: `pack.sh`, apt / pip / rustup set-up, `build_pool.py` (same 2263 cards / 1308 decks as on
Windows), the `.so` build (5 min at `-j 4`), import, `extras_check.py` ALL OK, the `equiv_check.py`
digests, the leak checks, and setup reruns (idempotent: pool skipped, cargo no-op). Random play gives the
same games as the Windows build: 1500 / 1503 wins over 3003 games.

Its `leak_check` also reported 2 on both platforms: an engine bug since fixed (Grand Tree / EvolveFromDeck
offered only the Pokémon the hidden deck held an Evolution for; the options now ask whether one is left in
the deck or the face-down Prizes, which the decklist tells). After the fix the same run gives 1500 / 1502
wins over 3002 games and `leak_check: 0`. Not run: the CUDA path on Linux (CUDA graphs,
`buffer: gpu`, bf16), and `cargo test --release` to completion; `setup.sh` builds the tests without fat LTO
because with it one test binary took over 25 min to link on that box. On CPU the trainer runs without
graphs or a GPU buffer, but even one 128 × 32 BC update takes over 10 min, so the CPU smoke test is shrunk.

### One unattended day (`day.sh`)

`tools/vast/day.sh` runs a whole rented day by itself and then **stops** the instance (never destroys it). Every
phase gets an absolute wall-clock end, fixed at the first start and kept in `/workspace/day.state`, so a slow phase
cannot push the next one past the stop. With `T = TOTAL_HOURS` (default 23.5):

| Phase | Default time box (23.5 h) | What runs | Output |
|---|---|---|---|
| A | 58% (13.6 h) | `vast_next` trainer + main / Crustle / pilot exploiters (the `start_next.sh` set-up), resumed from `runs/vast_next/latest.pt` or `RESUME_FROM` (default `runs/vast_4090/latest.pt`). Dead children are restarted (up to `MAX_TRIES`=3). `STOP_GRACE_MIN` (10) before the end every child gets a clean stop: a `runs/<name>/STOP` file (`train.py` / `exploit.py` check it each update) plus SIGINT. | `runs/vast_next/*`, `runs/nx_*` |
| B | 7.5% (1.8 h) | `meta_check.py` on a frozen copy of the newest checkpoint (`day_snapshot.pt`, tag `vast_next_u<update>`): net round robin of the 16 most-played international archetypes + the 4 most-played JP `*Mega_Kangaskhan*` archetypes (`--jp`), 3 lists each, 48 units (50% of B); ISMCTS on the top 6 + Crustle, Slowking, Rocket's Honchkrow (35%); `report` + `verdict` | `decks/meta_check/<tag>/report.md`, `verdict.json` with `META_CHECK PASS/FAIL` against the pass bar (section 5 of `decks/meta_check/report.md`) |
| C | rest minus 20 min (7.8 h) | `cotrain.py --deadline`: 2 rounds of (build with the newest ckpt, export, PPO on the built decks), then a final build with the most-trained pilot (35% of C). If B did not pass, the archetypes the verdict flags are excluded from the builder's seeds and meta field (`build.py` `exclude`), and the report says the results may be biased. | `decks/built/<tag>/report.md`, `decks/built/<tag>/<tag>_final/` |
| Final | | `tools/vast/day_summary.py` | `/workspace/day_summary.md`, then `vastai stop instance $CONTAINER_ID` |

Before phase A, `day.sh` refetches the Limitless online fields (`tools/fetch_limitless_online.py`, the 50 newest
Standard events with at least 32 players) and rewrites `configs/meta_weights.json` (`NO_FETCH=1` skips both). If
the network fails, the shipped files are kept.

**Pass bar with online data.** When `decks/limitless_online/meta.json` covers at least 6 field archetypes,
`meta_check.py verdict` replaces the top-8 criterion with two others:
- Spearman between the net's strength (weighted by the real online entry shares) and the real match win rate is
  at least 0.5;
- no archetype is more than 15 pp from its real match win rate.

The top-8 criterion is still reported. Run against the 9 Nov check (vast_4090 update 1120), this gives
rho +0.05 [-0.41, +0.50] over 13 archetypes. The largest gaps are Honchkrow -30 pp, Slowking -26 pp,
Crustle +24 pp and N's Zoroark -17 pp.

Each phase step retries up to `MAX_TRIES` times, resuming its own outputs. The play steps resume saved units, the
builds resume `state.pkl`, and the trainer resumes `latest.pt`. With `CONTAINER_ID` set, `autostop.sh` is also armed
for `T + 10 min` as a backstop in case `day.sh` itself dies. Without `CONTAINER_ID` (or with `NO_STOP=1`) the stop is
only logged. If `day.sh` is restarted, it resumes the same plan and skips finished phases; `FRESH_DAY=1` starts a new
day instead. Everything is logged to `/workspace/day.log`, with `=====` phase markers. Phase logs go to `day_B.log`
and `day_C.log`, and the trainer log to `runs/vast_next/stdout.log`.

```bash
# PC
git add -A && git commit -m "..."
PACK_DATA=1 bash tools/vast/pack.sh
scp -P PORT ../ptcg-vast.tar.gz root@HOST:/workspace/
ssh -p PORT root@HOST 'cd /workspace && tar xzf ptcg-vast.tar.gz && SKIP_SMOKE=1 bash PokemonTCG/tools/vast/setup.sh'
bash tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/vast_4090/latest.pt vast_next
ssh -p PORT root@HOST 'cd /workspace/PokemonTCG && bash tools/vast/day.sh start 23.5'
ssh -p PORT root@HOST 'cd /workspace/PokemonTCG && bash tools/vast/day.sh status'     # any time
bash tools/vast/sync.sh pull HOST PORT     # runs + day.log, day_summary.md (-> runs_day/), decks/meta_check/<tag>, decks/built/<tag>
```

A stopped instance can be started again from the vast console for the pull (its disk is kept). Destroy it after
the pull.

### Second day (`vast_next2`): pilot gap, distillation, one rotating exploiter

The first day taught three things. Three exploiters at once starved the trainer (it got ~16% of the GPU,
1.5k instead of 7k decisions/s). The fixed bots were saturated (~90% wins). And the first start ran out of memory
with three exploiters plus the trainer on 32 GB. `day.sh` now defaults to the following set-up:

| Piece | What it does | Keys |
|---|---|---|
| `tools/refresh_meta.sh` (pre-step) | Refreshes the online fields, online lists, JP City Leagues (`--days 14 --top 4`) and the 8 newest international events. Then `build_pool` (only when new lists arrived), `meta_weights`, and `pilot_gap` on the newest meta check. A failed step keeps the old files. The list fetchers need `external/pokemon-tcg-data`, so on the box they are skipped: run the script on the PC before `PACK_DATA=1 pack.sh`. | `NO_FETCH=1` (pilot gap only), `NO_LISTS`, `ONLINE_LIMIT`, `JP_DAYS`, `JP_TOP`, `RECENT`, `PILOT_MC` |
| `tools/pilot_gap.py` | For each archetype, from a meta check dir plus the online fields. `search_gain` = WR(search) - WR(net) on the same list pairs, opponents weighted by online entry share. `reality_gap` = real match WR - bot WR, with the bot side weighted exactly like the verdict. Both get 95% bootstrap intervals (units resampled per list pair, plus N(0, wr_se) on the real WR). Writes `decks/pilot_gap.json` + `.md`. Phase B writes another copy to `decks/meta_check/<tag>/`. | `--min-gain 0.08`, `--min-real 0.10`, `--floor 0.05`, `--cap 0.40` |
| Distill worker | `$DISTILL_WORKER --decks decks/pilot_gap.json --gpu-duty 0.25 --ckpt @CKPT@ --out @OUT@ --sims 128` (`py/python/search/distill_worker.py`) runs beside the trainer, and the trainer gets `--set distill.dir=<OUT>`. It is started only when the worker file exists and the decks file flags at least one deck. It is restarted if it dies and stopped at the end of phase A. | `DISTILL=0`, `DISTILL_SIMS` (128: at 16-64 sims the search does not find Slowking's Seek Inspiration), `DISTILL_WORKER`, `DISTILL_DECKS`, `DISTILL_DUTY`, `DISTILL_DIR`, `DISTILL_ARGS`, `DISTILL_CORES` |
| Rotating exploiter | Only one exploiter process runs at a time, cycling `exploit_next2_main -> crustle -> pilot -> main`, 2 h each. Each slot ends with a clean STOP, and each exploiter resumes its own `latest.pt`. Its snapshots go to `runs/exploiters/vast_next2`, which starts with the newest 6 vast_next exploiters. CUDA graphs are on when the GPU has >= 8 GB free at the slot start. On the laptop, graphs + GPU buffer took 1.31 GB and ran ~1.2k sps; host buffer without graphs took 1.17 GB and ran ~0.65k sps. The first exploiter starts 5 min after the trainer. `day_rotation.log` records the timeline and the trainer's sps at every switch (plus a sample every ~10 polls). | `EXP_ROTATION_MIN`, `EXP_CFGS` (order), `EXP_STOP_WAIT`, `EXP_START_DELAY`, `EXP_GRAPHS=auto/1/0`, `EXP_GRAPHS_MIN_FREE_MB`, `EXP_SEED_FROM`, `EXP_SEED_N` |
| `configs/vast_next2.yaml` | A copy of vast_next with four changes. Distillation at low weight (`distill.weight` 0.1, `value_weight` 0.05, every 2 updates). Fixed bots are 0.5% each (2% in total), with `adaptive_bots.floor` 0.005. Self is 0.50 and snapshots 0.28. `ppo.compile: auto` is on. `ppo_updates` is 7500 (5000 would end phase A early once vast_next is past ~4k; the longer cosine raises the LR at the resume point). It resumes from `RESUME_FROM`, default `runs/vast_next/latest.pt`. | |
| `ppo.compile: auto / true / false` | `torch.compile` of the learner's full-batch rollout forward and of the train step. `auto` benchmarks at startup (a few alternating iterations; the train step runs on a deep copy of model + optimizer, so the real weights are untouched) and keeps the faster path. It is off without CUDA, on Windows, or without triton. Errors and numerical mismatches fall back to eager or the configured path. `[compile]` lines in `stdout.log` report the choice and the speedup. `exploit.py` reads the same key. | `ppo.compile_backend` (inductor; `aot_eager` tests the plumbing), `ppo.compile_bench` (5) |

```bash
# PC, before packing: refresh the meta (+ pilot gap from the newest pulled meta check), commit, pack with data
bash tools/refresh_meta.sh
git add -A && git commit -m "meta refresh" && PACK_DATA=1 bash tools/vast/pack.sh
# box: the vast_next checkpoint from the first day must be at runs/vast_next/latest.pt (or RESUME_FROM)
bash tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/vast_next/latest.pt vast_next
ssh -p PORT root@HOST 'cd /workspace/PokemonTCG && bash tools/vast/day.sh start 23.5'
```

## Deck builder (`python/deckbuild/`)

Constructs decks from the whole searchable pool (2,263 cards) with the trained network as the pilot of both
seats. It does not only rank existing lists: children are made by the Rust builder's mutation / crossover /
repair (`ptcg::deck`), so any searchable card can enter a deck.

### Bindings (`py/src/builder_api.rs`, additive)

```python
ptcg_py.set_decks(env, decks, strict=True)   # replace a VecEnv's deck list with card-id lists (legal unless strict=False); restarts all envs
ptcg_py.schedule(env, [(match_id, deck0, deck1, seed), ...], restart=True)  # global queue: each env that starts a game pops the next match
ptcg_py.match_ids(env)                       # (N,) match id of each env's current game, -1 = not scheduled (read before step())
ptcg_py.pending(env); ptcg_py.unschedule(env); ptcg_py.env_decks(env)
ptcg_py.nash(matrix, iters=4000)             # equilibrium of the symmetric deck-choice game (ptcg::builder::nash)
dt = ptcg_py.DeckTools(pool_path)
dt.validate(deck) -> None | reason           # 60 cards, 4 per name across versions, ACE SPEC <= 1, >= 1 Basic
dt.random_deck(seed); dt.seeded_deck(core_id, seed, support=1, trainers=None)   # whole searchable pool
dt.mutate(deck, seed, values=None, temp=1.0); dt.crossover(a, b, seed); dt.repair(counts, seed); dt.counts(deck)
dt.descriptors(deck)   # primary_type, energy, pokemon, trainers, supporters, items, basics, stage1/2, rule_box,
                       # ace_spec, distinct, lines, max_hp, archetype ("Dragapult ex / Dusknoir"), key_cards
dt.searchable(); dt.labels(); dt.card_info(id); dt.to_text(deck); dt.from_text(text); dt.load(path)
sur = ptcg_py.Surrogate(n_cards, members=4, seed=1)   # ptcg::surrogate DeepFM matchup ensemble
sur.add(deck_counts, [opp_counts], [rate], games); sur.train(epochs); sur.predict(decks, opps, w, lam) -> [(mean, std)]
sur.predict_rates(deck, opps); sur.card_values(base, opps, w, lam); sur.trained; sur.n_data
```

With nothing scheduled, `new_game` takes the old path (same RNG draws), so `observe()` / `step()` are unchanged.
Scheduled games use the match's seed for `Game::new`, so every candidate meets an opponent on the same deals.
`set_decks` needs the env's deck list unshared: delete any `SearchPool` built on the env first (the arena does).

### Search loop (`build.py`)

- **Arena** (`arena.py`): one VecEnv, decks swapped per batch, matches queued in Rust; one batched bf16 forward
  over all active envs per step (raw policy, Gumbel sampling) or the ISMCTS search player
  (`pilot="search:CKPT,mode=is,..."`) for verification. Laptop (3050 Ti, 384 envs): ~40 games/s.
- **Results book**: points per ordered (deck, opponent), both seats, paired seeds `mix(base, opponent, k)`;
  cached and reused across racing rounds, field refreshes and generations.
- **Islands**: `islands.human` islands seeded from tournament lists (decks/real: the most played archetypes,
  round-robin) and `islands.scratch` islands seeded from scratch (random type-themed decks and
  archetype-seeded decks around a random searchable attacker), alternating on a ring; every
  `migrate_every` gens each island's best deck migrates to the next. Every deck records its parents, island,
  migrations and `human_frac` (1 = all ancestry from tournament seeds, 0 = all scratch, mixed via crossover of
  migrants), so the report says where the best decks came from.
- **Quality-diversity**: one MAP-Elites archive per island, cell = primary attack type x energy-count bin x
  Pokemon-count bin, bin edges slide to the quantiles of all decks seen. Racing survivors replace a cell's elite
  if better; any evaluated child may open an empty cell.
- **Surrogate screening**: `oversample` x `batch` children per island, ranked by UCB = surrogate mean +
  `beta` x ensemble std (+ `novelty` if the child opens an empty cell); `explore` fraction picked at random.
  Mutations are biased by the surrogate's per-card values for the island's best deck.
- **Racing**: successive halving per island (`race.rounds`, `race.units` units = 2 games per opponent in the
  first round, doubling).
- **Objective**: weighted mean − `objective.lam` x weighted std of win rates over the field (robust to bad
  matchups) − `sanity.dead_penalty` x dead copies (below).
- **Field = the real meta** (since 2026-11-11 Q4, where a builder "+5.7 pp" deck was −6.1 pp vs its seed on the real
  field): `field.source: online` takes every archetype of `decks/limitless_online/meta.json` with entry share >=
  `field.min_share` (up to `max_archetypes`) that has lists in decks/real -- Crustle, Slowking, Honchkrow, Basic Box
  included, **nothing excluded** -- weighted by its online entry share, `field.lists` representative lists each (best
  placing in the online events of the meta window and the `recent_events` newest top cuts first, distinct lists, one
  per event where possible). The builder's own elites (`field.elites`, <= `elites_per_arch` per archetype) share at most
  `field.elite_frac` (25%) of the weight: uniform mixed with the Nash equilibrium of the elites' own matrix (or PFSP).
  `exclude` now only removes archetypes from the island seeds; `flagged` (set by day.sh when the meta check fails) is a
  report banner + per-archetype columns, never an exclusion.
- **List sanity** (`sanity.py`, `test_sanity.py`): identical basic Energy under several pool ids (e.g. "Basic Grass
  Energy" sv2-278 / "Grass Energy" swsh12pt5-152) is canonicalised to one id on every deck entering the registry
  (mutation, crossover, repair, seeds, output). An evolution card is **dead** only if the list has no way to put it into
  play: no pre-evolution, no Rare Candy line (Stage 2 with its line's Basic), no own ability (Talonflame ex's Excited
  Dive with a Colorless Mega ex, Cinderace), no alias (Eevee ex), not a Seek Inspiration attack source -> soft penalty
  + report flag, no ban. Thin lines (1 pre-evolution for >= 2 evolutions) are flagged only. On the 2,890 lists in
  decks/real it flags 2 dead cards (conversion artefacts) and 3 thin lines.
- **Final**: (1) shortlist = top `final.top` + island bests + human seeds + the best list of the `meta_shortlist`
  most played archetypes, raw net vs the *verification field* (same archetypes, `verify.lists` lists each, elites
  <= 25%) on fresh seeds; (2) the top `verify.top` built decks, their seeds (closest human ancestor) and the
  `verify.best_meta` best meta lists are re-played with every pilot of `verify.pilots` (`CKPT` = the build's
  checkpoint, plus e.g. the previous day's) -- raw net (`net_games`) and ISMCTS `verify.search` (candidate seat
  searched, field = raw net of that pilot) to `search_games` per deck and pilot, in waves so all decks stay at the
  same n, time-boxed by `deadline` (or `verify.minutes`); opponents are scheduled proportionally to their weight
  (smooth round robin), seeds paired per (mode, opponent, unit). Ranking = conservative score: min over pilots and
  modes of the 95% lower bound (a search mode counts from `min_search_games`) − dead-card penalty. Built − seed paired
  differences per pilot; verdict **IMPROVEMENT** only if every pilot's primary difference (search, else net) has a
  positive lower bound. Output in `decks/built/<name>/`: `NN_<archetype>.txt` lists (finalists by conservative score
  first), `report.md` (field composition, verification, built-minus-seed, sanity), `report.json`, `log.txt`,
  `state.pkl` (rerun to resume, `--fresh` to restart, `--final-only` to redo the final evaluation).
- **Wall clock**: `deadline` (unix s, cotrain.py passes it) + `final.reserve_minutes`: the search stops when the next
  generation would eat into the reserve; the verification stops before a wave that would overrun the deadline.

```bash
python -I py/python/deckbuild/build.py --config py/python/deckbuild/configs/smoke.json   # laptop, ~25 min
python -I py/python/deckbuild/build.py --config py/python/deckbuild/configs/vast.json    # rented GPU, 6 h
python -I py/python/deckbuild/build.py --config ... --set budget_minutes=60 arena.n_envs=1024 ckpt=path/to.pt
```

### Co-training with the trainer

The network has only seen tournament decks; it may misplay (and so under-rate) a novel list. With
`cotrain.enabled=true` the builder writes its best (or, `novel_only`, its mostly-scratch) decks to
`cotrain.dir` (default `decks/built/cotrain/`, newest `keep` files kept). The trainer picks them up with the
config key `env.extra_decks` (a glob or list of globs; absent = off, the default) and `env.extra_repeat`
(copies of each in the dealing list). `cotrain.py` alternates the two:

```bash
python -I py/python/deckbuild/cotrain.py --build-config py/python/deckbuild/configs/vast.json \
    --train-config py/python/train/configs/vast_4090.yaml --rounds 4 --build-minutes 90 --train-minutes 120
```

Each round builds with the run's newest `latest.pt`, exports, then resumes PPO for `--train-minutes` with the
built decks in the self-play / league deal; the next build round re-judges everything with the improved pilot.

### On vast.ai

Same box set-up as above (`pack.sh`, `setup.sh`), then on the box, e.g. in tmux:

```bash
cd /workspace/PokemonTCG && source tools/vast/threads.sh
python -I py/python/deckbuild/build.py --config py/python/deckbuild/configs/vast.json 2>&1 | tee -a decks/built/vast.log
```

and copy `decks/built/vast/` back (`scp -P PORT -r root@HOST:/workspace/PokemonTCG/decks/built/vast decks/built/`).
`vast.json` is sized for a 4090-class card with >= 32 vCPU (2048 envs, 8 islands, batch 32, 10 meta + 6 elite
opponents, final 128 units per opponent, ISMCTS verification with 64 simulations). The game rate there is
not measured; expect it to be CPU-bound (engine steps) at roughly 8-15x the laptop's 40 games/s.

### Smoke results (laptop, 8 Nov 2026, `runs/long/best.pt` update 100)

Two ~22 min runs (`decks/built/smoke_v1/`: race units 1, field 6 meta + 3 elites; `decks/built/smoke/`: current
`smoke.json`, race units 2, scratch batch 4). Both: all generated decks legal (`py/tests/builder_check.py`: 1,450
mutants / crossovers / random / seeded decks), archives filled to 54-77 cells over 4 islands, racing spent most
games on the survivors, 37-45k search games at ~45 games/s, surrogate rank correlation +0.2..+0.7.

- `smoke`: the top deck (Dragapult ex / Dusclops, island 0, a mutant of the tournament list Dragapult_Dusknoir
  606/12) ranked first: 57.6% ±7.6 vs the evolved field against 48.7% for its seed (+9.0 ±10.9) and 54.5% for the
  best seed (+3.2); vs the tournament meta only it was level with its seeds (56.2 vs 55.5). **Not significant** at
  384 games per deck. `smoke_v1`: the best seed list stayed on top; the best built deck was level with its seed.
- Every built finalist descends from tournament seeds (some via migrants into scratch islands). The best pure
  scratch decks climbed from ~15% to ~40% vs the field in 15-18 generations, still far below the meta.
- At this budget the search mostly re-tunes tournament lists and selection noise (14-28 games per opponent in
  racing) is of the same size as the gains; a significant result needs the vast.ai scale (final 128 units per
  opponent gives about ±3%).
