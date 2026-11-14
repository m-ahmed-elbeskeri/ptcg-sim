#!/usr/bin/env bash
# Fifth rented day (lessons of day 4: u5969 beat its start u3754 55.4% [52.9, 57.9] after the lr was lowered).
# Run on the box from the repo root (tools/vast/chain_day5.sh does it right after day 4 on the same box):
#     bash tools/vast/start_day5.sh [HOURS=23.2]
# What differs from day 4 (start_day4.sh):
#   - CFG vast_next4.yaml: resume u5969 with a gentle lr (1.2e-4 at u5969 -> lr_min by ~u9200), entropy continuous
#   - no meta check (day.sh META_CHECK=0 default): phase B only freezes the checkpoint; its time goes to the builder
#   - builder: protected from-scratch islands + a "Best new decks" section (build.py islands.scratch_protect)
#   - exploiters runs/exploiters/vast_next4 seeded from vast_next3's newest; same rotation main / crustle / pilot
#   - second verification pilot u3754 (runs/vast_next/latest.pt), the day 4 start
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
R=py/python/train/runs
export CFG="${CFG:-$C/vast_next4.yaml}"
export RESUME_FROM="${RESUME_FROM:-$R/vast_next3/u5969.pt}"
export A_FRAC="${A_FRAC:-0.52}"
export NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_next.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export SEARCH_PROCS="${SEARCH_PROCS:-0}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next4_main.yaml $C/exploit_next4_crustle.yaml $C/exploit_next4_pilot.yaml}"
export EXP_SEED_FROM="${EXP_SEED_FROM:-$R/exploiters/vast_next3}"
export EXP_ROTATION_MIN="${EXP_ROTATION_MIN:-60}"
export GATE="${GATE:-1}"
export COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-1}" FINAL_FRAC="${FINAL_FRAC:-0.70}" FINAL_OVH="${FINAL_OVH:-1.5}" BUILD_OVH="${BUILD_OVH:-0.6}"
P2=$R/vast_next/latest.pt
export VERIFY_PILOT2="${VERIFY_PILOT2:-$( [ -f "$P2" ] && echo "$P2" || echo "$RESUME_FROM")}"
export H2H_MAX_S="${H2H_MAX_S:-2400}"
export FRESH_DAY=1
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (the starting checkpoint)" >&2; exit 1; }
[ -f decks/limitless_online/meta.json ] || { echo "missing decks/limitless_online/meta.json (the builder's field)" >&2; exit 1; }
unset NO_BUILD
exec bash tools/vast/day.sh start "$HOURS"
