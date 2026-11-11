#!/usr/bin/env bash
# Third rented day (configured from the 2026-11-11 local evaluation, evals/2026-11-11/report.md).
# Run on the box from the repo root after setup.sh and after uploading runs/vast_next/latest.pt (u3754):
#     bash tools/vast/start_day3.sh [HOURS=23.2]
# What differs from the defaults of day.sh:
#   - training ~80% of the day (vast_next2: resume u3754, 7500-update schedule, lam ramp 0.95->0.98, restarts 10%)
#   - distillation at 128 sims on decks/distill_next.json (Honchkrow / Dragapult / Hydrapple / Alakazam Dusknoir;
#     Slowking left out -- search never sets it up), low weight (vast_next2.yaml distill weight 0.1)
#   - one rotating exploiter, weighted toward Crustle (crustle, main, crustle, pilot)
#   - meta check with 128-sim search (~14% of the day), then a head-to-head of the final checkpoint vs u3754
#   - no deck builder (NO_BUILD=1) until its field / sanity rules are fixed
#   - NO_FETCH=1: refresh the meta on the PC before packing (tools/refresh_meta.sh), not unattended on the box
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
export CFG="${CFG:-$C/vast_next2.yaml}"
export RESUME_FROM="${RESUME_FROM:-py/python/train/runs/vast_next/latest.pt}"
export A_FRAC="${A_FRAC:-0.80}" B_FRAC="${B_FRAC:-0.14}"
export NO_BUILD="${NO_BUILD:-1}" NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_next.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export MC_S_PILOT="${MC_S_PILOT:-search:CKPT,mode=is,sims=128,leaves=4,batch=1024}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next2_crustle.yaml $C/exploit_next2_main.yaml $C/exploit_next2_crustle.yaml $C/exploit_next2_pilot.yaml}"
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (push it: tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/vast_next/latest.pt vast_next)" >&2; exit 1; }
exec bash tools/vast/day.sh start "$HOURS"
