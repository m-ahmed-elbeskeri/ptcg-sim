#!/bin/bash
# Q2: meta check (net pilot) of u3754 on the same archetype/list selection as decks/meta_check/vast_next_u3242
cd /c/Users/A/Downloads/PokemonTCG
while [ $(grep -c "" evals/2026-11-11/q1_h2h.jsonl) -lt 14 ]; do sleep 10; done
python -I -u py/python/deckbuild/meta_check.py play --out evals/2026-11-11/mc_u3754 --ckpt py/python/train/runs/vast_next/latest.pt \
  --tag net --top 16 --lists 3 --units 12 --envs 384 --max-batch 384 --jp "*Mega_Kangaskhan*" --jp-top 4 \
  --include Crustle Slowking Rocket_s_Honchkrow --log-every 120
echo Q2 PLAY EXIT $?
