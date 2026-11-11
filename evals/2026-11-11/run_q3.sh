#!/bin/bash
# Q3: search depth. Candidate deck piloted by net / ISMCTS (sims 32/128/256), field piloted by the raw net (u3754).
cd /c/Users/A/Downloads/PokemonTCG
C="decks/real/584/01_Slowking.txt decks/real/584/02_Rocket_s_Honchkrow.txt decks/real/606/03_Dragapult.txt decks/real/584/22_Hydrapple.txt"
F="decks/real/583/01_Dragapult.txt decks/real/584/09_Alakazam_Dudunsparce.txt decks/real/606/21_Basic_Box.txt"
O=evals/2026-11-11/q3_search.jsonl
U=${U:-8}
run() { python -I -u evals/2026-11-11/sidepilot.py --cand $C --field $F --units ${4:-$U} --envs ${2:-96} --texts --tag "$1" --cand-pilot "$3" --out $O; }
run net 128 net 32
run s32 96 "search:CKPT,mode=is,sims=32,leaves=4,batch=1024"
run s128 96 "search:CKPT,mode=is,sims=128,leaves=8,batch=1024"
run s256 96 "search:CKPT,mode=is,sims=256,leaves=8,batch=1024"
echo Q3 DONE
