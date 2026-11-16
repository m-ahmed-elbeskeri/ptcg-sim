#!/usr/bin/env bash
# Seventh rented day, on a FRESH box: day 6's u12373 + focus deals for the decks the bot pilots badly.
# After setup.sh, upload runs/vast_next5/day_snapshot.pt (u12373, the start) and runs/vast_next4/day5.pt (u9161, the
# 2nd verification pilot), then from the repo root:
#     bash tools/vast/start_day7.sh [HOURS=23.2]
# What differs from day 6 (start_day6.sh):
#   - CFG vast_next6.yaml: focus deals Zoroark 4% / Dragapult Dudunsparce 3% / Slowking 4% / Crustle 5%; lr ~1e-4 at the
#     resume -> lr_min by u15800; deal weights from the 2026-11-12..16 online results
#   - distill decks decks/distill_day7.json (Zoroark, Dragapult Dudunsparce, Honchkrow, Hydrapple)
#   - exploiters start fresh from the main (no seed dir on a new box)
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
R=py/python/train/runs
export CFG="${CFG:-$C/vast_next6.yaml}"
export RESUME_FROM="${RESUME_FROM:-$R/vast_next5/day_snapshot.pt}"
export A_FRAC="${A_FRAC:-0.52}"
export NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_day7.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export SEARCH_PROCS="${SEARCH_PROCS:-0}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next6_main.yaml $C/exploit_next6_crustle.yaml $C/exploit_next6_pilot.yaml}"
export EXP_SEED_FROM="${EXP_SEED_FROM:-$R/exploiters/vast_next5}"
export EXP_ROTATION_MIN="${EXP_ROTATION_MIN:-60}"
export GATE="${GATE:-1}"
export COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-1}" FINAL_FRAC="${FINAL_FRAC:-0.70}" FINAL_OVH="${FINAL_OVH:-1.5}" BUILD_OVH="${BUILD_OVH:-0.6}"
P2=$R/vast_next4/day5.pt
export VERIFY_PILOT2="${VERIFY_PILOT2:-$( [ -f "$P2" ] && echo "$P2" || echo "$RESUME_FROM")}"
export H2H_MAX_S="${H2H_MAX_S:-2400}"
export FRESH_DAY=1
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (the starting checkpoint)" >&2; exit 1; }
[ -f decks/limitless_online/meta.json ] || { echo "missing decks/limitless_online/meta.json (the builder's field)" >&2; exit 1; }
unset NO_BUILD
exec bash tools/vast/day.sh start "$HOURS"
