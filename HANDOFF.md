# Handoff: where the project stands and how to continue (written 2026-12-26)

Everything needed to pick this up on another PC: setup, the trained checkpoints, what every training day
did and what it taught, the known weaknesses of the bot, the vast.ai routine, and the recommended next step.
Start with sections 1-3; the rest is the record.

---

## 1. Status in one screen

- **Engine**: Rust Pokémon TCG simulator (`src/`), Standard H/I/J card pool, ~2,900 real tournament lists in `decks/real/`.
- **Bot**: 4.17M-parameter transformer (d 192, 4 layers, 6 heads, ff 512) trained with PPO self-play + league +
  exploiters + search distillation (`py/python/train/`). Plays at roughly **1630 on the user's rating scale**
  (scale anchored at u5969 = 1600; see section 4). The user still beats it by exploiting its blind spots.
- **Best checkpoint on hand: u12373** (end of day 6) -> `py/python/train/runs/vast_next5/day_snapshot.pt`
  (download with `bash tools/get_checkpoints.sh`). Day 7's u15073 is level with it (50.2%) and was never pulled
  (section 9).
- **Progress has stalled**: Elo per rented day went +38, +24, +10, 0. More days of the same recipe are not
  worth renting. The recommended next step is in section 8.
- **Play vs the bot**: `python -I py/python/play/server.py --port 8772 --ckpt py/python/train/runs/vast_next5/day_snapshot.pt`
  then open http://localhost:8772 (simple mode: pick archetypes; the bot plays each archetype's best list; coin flip;
  lethal solver on). `?advanced` in the URL shows the bot options.
- **Deck builder**: MAP-Elites island search piloted by the network (`py/python/deckbuild/build.py`); reports in
  `decks/built/<tag>/report.md` (headline: best deck per type, verified improvements, best new decks).

## 2. Setting up a new PC

Prerequisites: Git, Rust stable (`rustup`), Python 3.12/3.13 with PyTorch (CUDA build for an NVIDIA GPU),
`pip install numpy pyyaml scipy` (`tools/vast/requirements.txt`). Git Bash on Windows for the `.sh` scripts.

```bash
git clone https://github.com/m-ahmed-elbeskeri/ptcg-sim.git PokemonTCG && cd PokemonTCG
cargo build --release                                  # engine (+ cargo test --release to check it)
cd py && cargo build --release && cd ..                # Python bindings
cp py/target/release/ptcg_py.dll py/ptcg_py.pyd        # Windows
# Linux: cp py/target/release/libptcg_py.so py/ptcg_py.abi3.so
bash tools/get_checkpoints.sh                          # 4 checkpoints, 600 MB, from the GitHub release
```

Notes:
- The scripts run as `python -I ...` and add the user site-packages back themselves (torch/numpy may live there).
- `data/real_cards.json`, `data/coverage.json` and `decks/real/` are committed snapshots of the pool the bot
  trained on. `tools/build_pool.py` regenerates the tournament part but not the `decks/real/online-*` lists
  (those came from raw Limitless online standings, kept out of git because they hold player names;
  `tools/fetch_online_lists.py` re-fetches them).
- Quick checks: `python -I py/python/train/train.py --config py/python/train/configs/smoke.yaml --fresh`
  (a few minutes), or play a game on the play server.
- On a vast box instead: `PACK_DATA=1 bash tools/vast/pack.sh`, upload, `bash PokemonTCG/tools/vast/setup.sh`
  (builds, tests, ~1.5 min smoke train), upload checkpoints, then a `tools/vast/start_dayN.sh` (section 7).

## 3. Checkpoints (GitHub release `checkpoints-2026-12`)

Each is a full training checkpoint (`model`, `opt`, `league`, `state`, `update`, `env_steps`, `cfg`), so
`train.py` resumes from it with optimizer and league intact.

| asset | local path (what the configs expect) | what it is | rating |
|---|---|---|---|
| `u12373.pt` | `py/python/train/runs/vast_next5/day_snapshot.pt` | day 6 end; strongest available; play server + `start_day7.sh` start | ~1630 |
| `u9161.pt` | `py/python/train/runs/vast_next4/day5.pt` | day 5 end; 2nd verification pilot of day 7's builder | ~1624 |
| `u5969.pt` | `py/python/train/runs/vast_next3/u5969.pt` | day 4 end; the anchor of the rating scale | 1600 |
| `u3754.pt` | `py/python/train/runs/vast_next/latest.pt` | day 2 end | ~1562 |

Head-to-head: `python -I evals/2026-11-11/h2h.py --players --extra "base=A.pt" "new=B.pt" --only-vs new --games 3072 --bot-games 0 --out FILE.jsonl`
(`h2h.py` SKIPS pairs already present in `--out`: always use a fresh file).

## 4. Training history (rented RTX 5090 days on vast.ai)

Rating scale: the user calls u5969 "a solid 1600"; the rest follow from measured head-to-heads.

| day | run / config | start -> end | head-to-head | rating | what changed / what happened |
|---|---|---|---|---|---|
| 1 | vast_4090 | fresh -> u2291 | | | first run |
| 2 | vast_next | -> u3242, co-train -> u3754 | | ~1562 | meta check FAIL (rho +0.02); builder favoured Hydrapple/Meganium |
| 3 | vast_next2 | u3754 -> u5047 (+co-train u5382) | u3754 beat u5047 53.6% | ~1540 | **lost strength**: stretched cosine pushed lr up to 4.6e-4; ~9 h lost to a league GPU-cache thrash (fixed d97e8fe) |
| 4 | vast_next3 | restart from u3754 -> u5969 | u5969 beat u3754 55.4% [52.9, 57.9] | 1600 | lr 2.5e-4, lam 0.95, Go-Explore restarts off: first real gain since day 2 |
| 5 | vast_next4 | u5969 -> u9161 | 53.5% [51.7, 55.3] (3072 g) | ~1624 | gentle lr (1.2e-4 at the resume -> 5e-5). Its built-in gate was a no-op (stale results file, fixed c26d81c) |
| 6 | vast_next5 | u9161 -> u12373 | 51.5% [49.0, 54.0] | ~1630 | Crustle focus deals (10%); fixed the Crustle+Psyduck blind spot; builder's first verified deck improvement |
| 7 | vast_next6 | u12373 -> u15073 | 50.2% | ~1630 | focus deals for Zoroark / Slowking / Dragapult Dudunsparce: **no effect**; plateau |

Throughput on one 5090: ~10k env steps/s with one exploiter rotating beside the trainer (12 of 24 cores to the
trainer). A 23.2 h day = ~12 h training (phase A), h2h + gate, ~11 h deck builder (phase C), self-stop.

## 5. Learnings (what worked, what did not)

**Optimisation**
- Never stretch the cosine schedule (raising `ppo_updates` on a resume): the lr at the resume update jumps
  (day 3: to 4.6e-4) and strength drops ~80 Elo in hours. Instead pick `optim.lr` and `ppo_updates` so the lr at the
  resume update is the one you want: `lr(u) = lr_min + 0.5 (lr - lr_min)(1 + cos(pi (u - warmup)/(ppo_updates - warmup)))`.
  Day 7 used lr 5e-4 / ppo_updates 15800 -> 1e-4 at u12373. A next day from u15073 needs a new pair.
- What gained strength: lr 1e-4 to 2.5e-4 at the resume, lam 0.95, Go-Explore restarts off, entropy continuous
  with the previous day (`ent_start` set so there is no jump).
- Gains shrank every day (+38, +24, +10, 0): the current net/recipe is at its limit.

**Curriculum ("focus deals", `league.focus` in the config, `ppo.Dealer`)**
- Dealing a matchup more often fixes SHORT plans: Crustle + Psyduck (Damp blocks Dusknoir's Cursed Blast; the fix is
  Boss's Orders on Psyduck, knock it out, then Cursed Blast). After day 6 the Dusknoir bot does exactly that.
- It does NOT fix multi-turn setup engines: N's Zoroark (real win rate 52%, bot 25%, first attack ~turn 6),
  Slowking (real 47%, bot 2-15%), Dragapult Dudunsparce (real 54%, bot 46%). Day 7 dealt them ~11% of games:
  48-game tests before/after: Zoroark 16 -> 17, Slowking 1 -> 3, Dragapult Dudunsparce 22 -> 17. No change.
- Slowking is not an engine bug: Seek Inspiration is offered and resolves correctly (scripted pilot: 181 uses in
  32 games). The bot discards Slowpoke/Slowking and never sets up "stack the top card (Academy at Night /
  Ciphermaniac's Codebreaking), then Seek". ISMCTS at any tested depth does not find it either.
- `has:CardA,CardB` deck patterns (`envutil.match_decks`) select lists by content; focus entries use them.

**Evaluation**
- Judge progress by head-to-head between checkpoints (3072 games, fresh results file) and the builder; the fixed
  bots (heuristic / greedy / random) are saturated at 94-99%.
- Meta check (bot strength vs real Limitless win rates) is OFF (`META_CHECK=0`, user's call): real win rates are
  confounded by player skill (popular decks get weaker pilots). If it returns, fit a joint player-skill +
  deck-strength model on Limitless data.
- `watch_games.py` (raw-net games with readable decision logs, `--metrics crustle|slowking|honchkrow`) is the
  quickest way to see a blind spot. The trainer's behaviour.csv "wasted ex attacks into Crustle" overstates waste:
  Phantom Dive into Crustle still spreads 60 to the bench.
- Search: the play server's bot = network + ISMCTS (128 sims) + an exact **lethal solver**
  (`py/python/search/lethal.py`: OR over own moves / AND over opponent decisions within the turn, 6 determinized
  worlds, acts only when >= 5 of 6 worlds win). It only sees ONE turn, so two-turn plans stay the net's job.

**Deck builder**
- Built decks rarely beat their tournament seeds: day 6 had the first verified improvement (Alakazam / Dudunsparce,
  +4.5 to +8.1 over its seed under both pilots) but it only matched the best existing Alakazam list.
- From-scratch ("new") decks are junk (2-6% vs the field): they should start from a working core (evolution line +
  energy + search), not random cards. Dead cards (e.g. Raichu without Pikachu) now cost 0.04 per copy and never
  reach the headline tables (4f0044d). Decks are typed by their main Pokémon line, not by a tech attacker.
- Builder rankings were inflated for Crustle while the bot misplayed into it; after day 6 Crustle fell from 1st
  to 9th, Hydrapple / Meganium is top (70% vs the field, 66% worst-pilot).

**Engine / tooling fixes worth knowing**
- Rare Candy fires OnEvolve abilities; Golden Flame needs a Benched Ethan's Pokémon; Team Rocket's Watchtower
  removes Colorless Pokémon's Abilities (that is why Mega Kangaskhan's Run Errand vanishes: correct).
- vast boxes: always use `/venv/main/bin/python` (the system python3 has no torch). day.sh, run.sh, autostop.sh,
  start_next.sh (ed5d7af) and setup.sh (bfa58d2) prefer it.

## 6. Decks: what is strong right now

Real online results 2026-11-12..16 (24 events, 2,622 players; `decks/limitless_online/meta.json`):

| archetype | real win rate | share | day 6 bot round robin (both seats net, 96 games) |
|---|---|---|---|
| Dragapult Dudunsparce | 54.4% | 3.2% | 46% (underplayed) |
| Ogerpon / Meganium / Hydrapple | 53.9% | 3.7% | 71% |
| Dragapult Dusknoir | 53.4% | 1.7% | 55% |
| N's Zoroark | 52.1% | 3.5% | 25% (bot cannot pilot it) |
| Dragapult | 51.0% | 11.4% (most played, rising) | 52% |

Day 6 builder, best deck per type (lists in `decks/built/vast_next5_u12373/vast_next5_u12373_final/best_by_type/`):
Grass Hydrapple ex / Meganium 70%, Colorless Mega Lopunny ex / Dudunsparce 60%, Psychic Alakazam Dudunsparce 59%,
Water Mega Froslass ex / Mega Lopunny ex 57%, Dragon Dragapult 42%, Darkness N's Zoroark 40%.

## 7. Running a training day on vast.ai

1. Commit, then `PACK_DATA=1 bash tools/vast/pack.sh` (packs HEAD, LF endings, plus the deck pool).
2. Rent: 1x RTX 5090, >= 24 cores, >= 48 GB RAM, 60 GB disk, template **PyTorch (Vast)**. ~$0.55-0.70/hr; a day
   ~$14-16. Offers vanish within minutes: agree a price ceiling, not an offer id. Avoid China-region hosts (slow
   access to crates.io / PyPI for setup).
3. Use the box's **direct** SSH (console -> key icon); the `sshN.vast.ai` proxy hung on long transfers.
4. Upload the pack + checkpoints, `bash PokemonTCG/tools/vast/setup.sh`, then e.g.
   `setsid nohup bash tools/vast/start_day7.sh 23.2 > /workspace/start.out 2>&1 &`.
   day.sh runs in tmux `day`; log `/workspace/day.log`; `bash tools/vast/day.sh status`.
5. day.sh phases: A training (+ exploiter rotation main/crustle/pilot, distill worker), h2h + GATE (keeps the new
   checkpoint unless the start beats it), B (meta check, off), C builder + co-train, summary, then it STOPS the box.
6. Chaining the next day on the same box: `chain_day6.sh` pattern (waits for phase C, kills day.sh so it cannot
   stop the box, waits for the builder, writes reports, starts the next start_day script).
7. Getting results off a STOPPED box: starting it may hang in "Scheduling..." (its GPU re-rented). Then rent a
   cheap box (~$0.07/hr), "Copy instance data" source -> destination (`/workspace`), pull from it, destroy it.
   A box can destroy itself: `vastai destroy instance $CONTAINER_ID --api-key $CONTAINER_API_KEY`
   (both in `/proc/1/environ`).
8. A stopped box still bills storage (~$0.33/day for 60 GB): destroy it once the results are pulled.
9. Other instances on the vast account may belong to other projects: check the instance id before touching one.

## 8. Recommended next step (agreed direction, not started)

Do NOT rent more days of the current recipe. In order:
1. **New inputs, same model** (compatible with the u12373/u15073 checkpoints; categorical fields have 64 values,
   only a few used): (a) known deck ORDER: today `py/src/encode.rs` aggregates the known top/bottom cards of
   the own deck into one token per distinct card with a count (`w.cards(zone::DECK_TOP_KNOWN, ...)`), so the
   net cannot tell which card is on top; emit one token per known card with its position in the slot field;
   (b) why an Ability is blocked (Damp, Watchtower) as a category on the ability token; (c) a per-attack damage
   preview if a float slot is free. Smoke-train locally from u12373, then one rented day; test with the same
   48-game Zoroark / Slowking / Dragapult Dudunsparce matchups and a 3072-game h2h.
2. If that does not move the setup decks: a **bigger network** (8 layers, ~15-20M params), warm-started by
   distilling the current bot (it plays a few hundred thousand games, the new net learns its moves and values),
   then PPO. Do not train a big net from scratch.
3. Training-side alternative for multi-turn plans: search that looks two turns ahead when making distillation
   targets.
4. Builder: seed from-scratch islands with working cores.
5. Skipped on purpose: a Slowking-only scripted teacher (too narrow).

## 9. Loose ends

- **Day 7 box (vast instance 60989576, Taiwan)** stopped itself 2026-11-17 and was never pulled or destroyed: it
  holds u15073 (`runs/vast_next6/day_snapshot.pt`), the day 7 builder report (`decks/built/vast_next6_u15073/`,
  field 2026-11-12..16) and logs, and bills storage (~$0.33/day) until destroyed. Needs the user logged in to
  vast to start/copy/destroy it.
- `tools/vast/pack.sh` comments still say the repo has no remote (it is on GitHub now).
- Day 7 results known without the box: u15073 vs u12373 50.2% (gate kept u15073), Crustle exploiter
  win rate 36% -> 39%, focus decks unchanged (section 5).

## 10. Map of the repo

- `src/` engine (rules, cards, effects); `tests/` engine tests; `data/` card data and effects; `decks/` lists.
- `py/src/` bindings (`encode.rs` = what the network sees, `view.rs` = JSON views for the play server).
- `py/python/train/` PPO trainer, league, exploiters, behaviour metrics, configs (`configs/vast_next6.yaml` newest).
- `py/python/search/` ISMCTS pool, players, distill worker, lethal solver.
- `py/python/deckbuild/` builder, cotrain, meta check, watch_games, sanity (dead cards).
- `py/python/play/` play server + web UI (records of played games in `records/`, gitignored).
- `tools/` data fetchers, pool builder, meta weights; `tools/vast/` the rented-day scripts.
- `runs_day3/`, `runs_day6/` day logs and summaries; `evals/` evaluation scripts and write-ups.
- Long-form docs: `README.md`, `py/README.md` (very detailed), `PLAN.md`, `EFFECTS.md`.
