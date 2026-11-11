#!/usr/bin/env bash
# Third rented day (configured from the 2026-11-11 local evaluation, evals/2026-11-11/report.md).
# Run on the box from the repo root after setup.sh and after uploading runs/vast_next/latest.pt (u3754):
#     bash tools/vast/start_day3.sh [HOURS=23.2]
# What differs from the defaults of day.sh:
#   - A 52%: training (vast_next2: resume u3754, 7500-update schedule, lam ramp 0.95->0.98, restarts 10%)
#   - distillation at 128 sims on decks/distill_next.json (Honchkrow / Dragapult / Hydrapple / Alakazam Dusknoir;
#     Slowking left out -- search never sets it up), low weight (vast_next2.yaml distill weight 0.1)
#   - one rotating exploiter, weighted toward Crustle (crustle, main, crustle, pilot)
#   - B 10%: meta check with 128-sim search, then a head-to-head of the final checkpoint vs u3754 (<= 40 min)
#   - C the rest (8.5 h of 23.2 h minus the h2h, ~7.8-8.4 h): the deck builder IS on (fixed after evals/2026-11-11 Q4):
#     field = the real online meta (decks/limitless_online/meta.json shares incl. Crustle / Slowking / Honchkrow /
#     Basic Box, 2 lists per archetype, builder elites <= 25%), dead-card penalty + Energy canonicalisation; 1
#     co-training round (~2.4 h: build ~36 search min + ~22 min evaluation, ~1.2 h PPO with the built decks), then the
#     final build: FINAL_FRAC 0.70 of C (~5.5-5.9 h) = ~2.2-2.4 h search + ~3.3-3.5 h final evaluation and verification
#     of the top 8 built decks + their seeds + the
#     3 best meta lists against the real field (3 lists per archetype) with TWO pilots (newest vast_next2 ckpt and
#     u3754 = runs/vast_next/latest.pt), raw net (2048 games each) and ISMCTS s128 (target 512 games each,
#     time-boxed to the end of C; the report gives the achieved n), conservative ranking, built-minus-seed per pilot
#   - NO_FETCH=1: refresh the meta on the PC before packing (tools/refresh_meta.sh), not unattended on the box
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
HOURS="${1:-23.2}"
C=py/python/train/configs
export CFG="${CFG:-$C/vast_next2.yaml}"
export RESUME_FROM="${RESUME_FROM:-py/python/train/runs/vast_next/latest.pt}"
export A_FRAC="${A_FRAC:-0.52}" B_FRAC="${B_FRAC:-0.10}"
export NO_FETCH="${NO_FETCH:-1}"
export DISTILL_DECKS="${DISTILL_DECKS:-decks/distill_next.json}" DISTILL_SIMS="${DISTILL_SIMS:-128}"
export MC_S_PILOT="${MC_S_PILOT:-search:CKPT,mode=is,sims=128,leaves=4,batch=1024}"
export EXP_CFGS="${EXP_CFGS:-$C/exploit_next2_crustle.yaml $C/exploit_next2_main.yaml $C/exploit_next2_crustle.yaml $C/exploit_next2_pilot.yaml}"
# phase C: builder + one co-training round + the final build with two-pilot / ISMCTS verification
export COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-1}" FINAL_FRAC="${FINAL_FRAC:-0.70}" FINAL_OVH="${FINAL_OVH:-1.5}" BUILD_OVH="${BUILD_OVH:-0.6}"
export VERIFY_PILOT2="${VERIFY_PILOT2:-$RESUME_FROM}"
export H2H_MAX_S="${H2H_MAX_S:-2400}"
[ -f "$RESUME_FROM" ] || { echo "missing $RESUME_FROM (push it: tools/vast/sync.sh push-ckpt HOST PORT py/python/train/runs/vast_next/latest.pt vast_next)" >&2; exit 1; }
[ -f decks/limitless_online/meta.json ] || { echo "missing decks/limitless_online/meta.json (the builder's field)" >&2; exit 1; }
ls -d decks/real/online-* >/dev/null 2>&1 || echo "WARN no decks/real/online-* lists: the builder's field falls back to fewer archetypes (pack them with PACK_DATA=1)" >&2
unset NO_BUILD
exec bash tools/vast/day.sh start "$HOURS"
