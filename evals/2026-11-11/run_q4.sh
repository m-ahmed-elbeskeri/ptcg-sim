#!/bin/bash
# Q4: built #1 Hydrapple ex/Meganium vs its seed Hydrapple 584/22 vs Dragapult 606/11, each vs the real-meta field
# (13 archetypes incl. Crustle/Slowking/Honchkrow, one list each, weighted by Limitless online share), same pilot both seats.
cd /c/Users/A/Downloads/PokemonTCG
C="decks/built/vast_next_u3242/vast_next_u3242_final/01_Hydrapple_ex_Meganium.txt decks/real/584/22_Hydrapple.txt decks/real/606/11_Dragapult.txt"
F=$(python -I -c "import json;print(' '.join(json.load(open('evals/2026-11-11/q4_field.json'))['paths']))")
O=evals/2026-11-11/q4_decks.jsonl
python -I -u evals/2026-11-11/sidepilot.py --cand $C --field $F --units 40 --envs 256 --tag net_u3754 --out $O
python -I -u evals/2026-11-11/sidepilot.py --ckpt py/python/train/runs/vast_4090/latest.pt --cand $C --field $F --units 40 --envs 256 --tag net_u2291 --out $O
P="search:CKPT,mode=is,sims=64,leaves=8,batch=1024"
python -I -u evals/2026-11-11/sidepilot.py --cand $C --field $F --units ${SU:-3} --envs 117 --tag s64_u3754 --cand-pilot "$P" --field-pilot "$P" --out $O
echo Q4 DONE
