#!/usr/bin/env bash
# Fourth rented day (lessons of day 3: runs_day3/day_summary.md, decks/built/vast_next2_u5047/report.md).
# Run on the box from the repo root after setup.sh and after uploading the starting checkpoint to RESUME_FROM:
#     bash tools/vast/start_day4.sh [HOURS=23.2]
# What differs from day 3 (start_day3.sh):
#   - CFG vast_next3.yaml: exploiter league weight 0.20 -> 0.10, max_gpu_nets 64 (the day-3 cache thrash), lam 0.98,
#     ppo_updates 9000; engine fixes (Rare Candy fires OnEvolve / Psychic Draw, Golden Flame needs an Ethan's Pokémon)
#   - exploiters: shorter slots (60 min instead of 120), rotation main / crustle / pilot (no double Crustle)
#   - h2h + GATE right after phase A: if the starting checkpoint beats the new one (lower 95% bound > 50%), phases B / C
#     use the starting checkpoint (the new one is kept as runs/vast_next3/latest_rejected.pt)
#   - search on all cores (SEARCH_PROCS=0 -> min(8, cores/3) worker processes) for the meta check (MC_S_ENVS 512) and
#     the builder's verification (top 8 decks); the built report leads with a Recommendation that only counts a built
#     deck when it beat its seed under EVERY pilot, and flags basic-Energy swings >= 4 vs the seed
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
export CFG="${CFG:-$C/vast_next3.yaml}"
# starting checkpoint: u3754 (runs/vast_next/latest.pt), the strongest in the local round robin
# (runs_day3/h2h_local.jsonl: u3754 beat u5047 53.2% [50.7, 55.7] and u5382 52.1% [49.6, 54.6]); upload it there
export RESUME_FROM="${RESUME_FROM:-py/python/train/runs/vast_next/latest.pt}"
export A_FRAC="${A_FRAC:-0.52}" B_FRAC="${B_FRAC:-0.10}"
export NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_next.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export MC_S_PILOT="${MC_S_PILOT:-search:CKPT,mode=is,sims=128,leaves=4,batch=1024}" MC_S_ENVS="${MC_S_ENVS:-512}"
export SEARCH_PROCS="${SEARCH_PROCS:-0}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next3_main.yaml $C/exploit_next3_crustle.yaml $C/exploit_next3_pilot.yaml}"
export EXP_ROTATION_MIN="${EXP_ROTATION_MIN:-60}"
export GATE="${GATE:-1}"
# phase C: builder + one co-training round + the final build with two-pilot / ISMCTS verification
export COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-1}" FINAL_FRAC="${FINAL_FRAC:-0.70}" FINAL_OVH="${FINAL_OVH:-1.5}" BUILD_OVH="${BUILD_OVH:-0.6}"
# second verification pilot: day 3's u5382 (runs/vast_next2/latest.pt), a different checkpoint from the start, so the
# two pilots still differ when the gate falls back to the start; falls back to RESUME_FROM when not uploaded
P2=py/python/train/runs/vast_next2/latest.pt
export VERIFY_PILOT2="${VERIFY_PILOT2:-$( [ -f "$P2" ] && echo "$P2" || echo "$RESUME_FROM")}"
export H2H_MAX_S="${H2H_MAX_S:-2400}"
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (upload the starting checkpoint there)" >&2; exit 1; }
[ -f decks/limitless_online/meta.json ] || { echo "missing decks/limitless_online/meta.json (the builder's field)" >&2; exit 1; }
ls -d decks/real/online-* >/dev/null 2>&1 || echo "WARN no decks/real/online-* lists: the builder's field falls back to fewer archetypes (pack them with PACK_DATA=1)" >&2
unset NO_BUILD
exec bash tools/vast/day.sh start "$HOURS"
