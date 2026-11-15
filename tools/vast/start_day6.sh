#!/usr/bin/env bash
# Sixth rented day: day 5's gated checkpoint + Crustle focus matchups (vast_next5.yaml league.focus).
# Run on the box from the repo root (tools/vast/chain_day6.sh does it right after day 5 on the same box):
#     bash tools/vast/start_day6.sh [HOURS=23.2]
# What differs from day 5 (start_day5.sh):
#   - CFG vast_next5.yaml: ~10% of the learner's games are Crustle matchups (Crustle + Psyduck vs Dusknoir decks,
#     Crustle vs Dusknoir decks, Crustle vs anything); lr ~1.1e-4 at the resume -> lr_min by u12500
#   - RESUME_FROM runs/vast_next4/day5.pt (chain_day6.sh's frozen copy of day 5's day_snapshot.pt: the checkpoint
#     day 5's gate kept, i.e. u5969 again if the gate rejected day 5's)
#   - exploiters runs/exploiters/vast_next5 seeded from vast_next4's newest
#   - second verification pilot u5969 (runs/vast_next3/u5969.pt), the day 5 start
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
R=py/python/train/runs
export CFG="${CFG:-$C/vast_next5.yaml}"
export RESUME_FROM="${RESUME_FROM:-$R/vast_next4/day5.pt}"
export A_FRAC="${A_FRAC:-0.52}"
export NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_next.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export SEARCH_PROCS="${SEARCH_PROCS:-0}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next5_main.yaml $C/exploit_next5_crustle.yaml $C/exploit_next5_pilot.yaml}"
export EXP_SEED_FROM="${EXP_SEED_FROM:-$R/exploiters/vast_next4}"
export EXP_ROTATION_MIN="${EXP_ROTATION_MIN:-60}"
export GATE="${GATE:-1}"
export COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-1}" FINAL_FRAC="${FINAL_FRAC:-0.70}" FINAL_OVH="${FINAL_OVH:-1.5}" BUILD_OVH="${BUILD_OVH:-0.6}"
P2=$R/vast_next3/u5969.pt
export VERIFY_PILOT2="${VERIFY_PILOT2:-$( [ -f "$P2" ] && echo "$P2" || echo "$RESUME_FROM")}"
export H2H_MAX_S="${H2H_MAX_S:-2400}"
export FRESH_DAY=1
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (the starting checkpoint)" >&2; exit 1; }
[ -f decks/limitless_online/meta.json ] || { echo "missing decks/limitless_online/meta.json (the builder's field)" >&2; exit 1; }
unset NO_BUILD
exec bash tools/vast/day.sh start "$HOURS"
