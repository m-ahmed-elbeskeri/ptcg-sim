#!/bin/bash
cd /c/Users/A/Downloads/PokemonTCG
until grep -q "Q2 PLAY EXIT" evals/2026-11-11/q2_play.log; do sleep 10; done
M=evals/2026-11-11/mc_u3754
python -I -u py/python/deckbuild/meta_check.py report --out $M --tags net --boot 1000 > evals/2026-11-11/q2_report.log 2>&1
python -I -u py/python/deckbuild/meta_check.py verdict --out $M >> evals/2026-11-11/q2_report.log 2>&1
python -I tools/pilot_gap.py --mc $M --out evals/2026-11-11/pilot_gap_u3754.json >> evals/2026-11-11/q2_report.log 2>&1
echo Q2 DONE >> evals/2026-11-11/q2_report.log
bash evals/2026-11-11/run_q3.sh > evals/2026-11-11/q3.log 2>&1
bash evals/2026-11-11/run_q4.sh > evals/2026-11-11/q4.log 2>&1
