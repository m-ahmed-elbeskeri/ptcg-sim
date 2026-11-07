# Encoding brief (batches new/batch1..6)

You encode real Pokémon TCG card text into the engine's JSON effect language.
Project root: /c/Users/A/Downloads/PokemonTCG (Windows; use bash paths).

## Read first
- `EFFECTS.md`: the whole language. Round 1–3 sections add many ops, conditions, choice-driven fields, triggers, costs, immunity and energy provision. Use the newest forms.
- `src/cards.rs`: exact op, field and condition names. Serde silently ignores unknown fields inside an op, so check every name against this file.
- Style examples:
  - Pokémon: `data/effects/pokemon/batch*.json`
  - Trainers: `data/effects/trainers.json`, `data/effects/trainers/extra.json`
  - Energy: `data/effects/energy.json`
- `data/effects/todo/FEATURES.md`: background on design decisions.

## Your input and output
- **Input:** `data/effects/todo/new/batch<N>.json` (card id, all printing ids, printed text).
- **Output (write ONLY these):**
  - Pokémon: `data/effects/pokemon/new<N>.json`, keyed by the card `id`:
    `{"<id>": {"ability": {...}, "attacks": {"Attack Name": {...}}}}`
  - Trainers: `data/effects/trainers/new<N>.json`, keyed by card name.
  - Energy: `data/effects/energy_new<N>.json`, keyed by card name (it is merged later).
- **Never** edit Rust, tools, other batches or shared data files. Another engineer is changing the engine right now (Round 4: attack copying, evolution rules, the 8-slot Bench).

## Rules
- Encode the printed text exactly. Every real decision belongs to the player: use the choice-driven forms, never "pick the best".
- Write `"approx": "..."` only when the encoding is not exact, and say precisely what differs. Never invent effects. Never encode something **stronger** than printed. If you can't express a drawback, leave the effect out (weaker) and say so.
- Cards needing a Round 4 feature (copying another attack, evolution-rule changes, devolving, the 8-slot Bench): encode everything else, and put `"approx": "needs-R4: <what>"` on the affected attack or ability.
- Batches 7–12 only: for any other mechanic the language lacks, encode everything else and write `"approx": "needs-R5: <what>"`. Never write something stronger than printed; leave the effect out instead.
- Include an attack only if it has text to encode. Base damage is imported from the printed number. For "N×" attacks set `"damage": 0` and use a Per… op.
- "You may" effects use the optional / yes-no forms from EFFECTS.md.

## Validate (must pass before you finish)

```bash
cd /c/Users/A/Downloads/PokemonTCG
python -I tools/build_pool.py --only data/effects/pokemon/new<N>.json --out /c/Users/A/AppData/Local/Temp/claude/bfd1fb20613d9d9d/d2f47b7e-392c-48ef-8439-48edabe1e231/scratchpad/newpool<N>.json
./target/snap/ptcg.exe cards --cards /c/Users/A/AppData/Local/Temp/claude/bfd1fb20613d9d9d/d2f47b7e-392c-48ef-8439-48edabe1e231/scratchpad/newpool<N>.json > /dev/null && echo LOADS
```

- Use the **snapshot** binary `target/snap/ptcg.exe`, NOT `target/release`, which is being rebuilt. Never run `cargo`.
- If the snapshot rejects an op that EFFECTS.md documents as new in Round 4, mark it needs-R4 instead.
- Also check with Python that every id and attack/ability name you wrote exists in your input batch.

## Final report (short)
- exact / approx / needs-R4 counts;
- missing language features, each with a count and an example;
- the 10 most interesting cards (combo potential).
