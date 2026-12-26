#!/usr/bin/env bash
# Download the trained checkpoints from the GitHub release into the paths the configs and scripts expect.
# Checkpoints are too big for git (150 MB each), so they live on a release:
#     https://github.com/m-ahmed-elbeskeri/ptcg-sim/releases/tag/checkpoints-2026-12
# Run from the repo root (Git Bash on Windows, or any Linux/macOS shell):
#     bash tools/get_checkpoints.sh            # all four (600 MB)
#     bash tools/get_checkpoints.sh u12373     # only the newest
# Each file is a full training checkpoint (model + optimizer + league state), so train.py resumes from it.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
TAG="${TAG:-checkpoints-2026-12}"
BASE="https://github.com/m-ahmed-elbeskeri/ptcg-sim/releases/download/$TAG"
R=py/python/train/runs
# asset -> local path (see HANDOFF.md "Checkpoints")
declare -A DEST=(
  [u12373]="$R/vast_next5/day_snapshot.pt"   # day 6 end, the strongest bot here (~1630 on the user's scale)
  [u9161]="$R/vast_next4/day5.pt"            # day 5 end
  [u5969]="$R/vast_next3/u5969.pt"           # day 4 end (the "1600" anchor of the rating scale)
  [u3754]="$R/vast_next/latest.pt"           # day 2 end (~1560)
)
want=("$@"); [ ${#want[@]} -gt 0 ] || want=(u12373 u9161 u5969 u3754)
for a in "${want[@]}"; do
  d="${DEST[$a]:-}"; [ -n "$d" ] || { echo "unknown checkpoint $a (have: ${!DEST[*]})" >&2; exit 1; }
  if [ -f "$d" ]; then echo "have $d"; continue; fi
  mkdir -p "$(dirname "$d")"
  echo "downloading $a.pt -> $d"
  curl -fL --retry 3 -o "$d.part" "$BASE/$a.pt" && mv "$d.part" "$d"
done
# the play server's "strongest" config and start_day7.sh use u12373 at runs/vast_next5/day_snapshot.pt
echo "done"
