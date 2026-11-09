#!/usr/bin/env bash
# Restart the trainer (resuming latest.pt) if it exits before the auto-stop deadline, so a crash at night
# doesn't leave a paid GPU idle. Gives up after MAX_RESTARTS within the run (a crash loop is a real bug).
#
#     nohup bash tools/vast/watchdog.sh CONFIG [train.py args...] > /workspace/watchdog.log 2>&1 &
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
CFG="$1"; shift
MAX_RESTARTS="${MAX_RESTARTS:-5}"
n=0
echo "$(date) watchdog on: $CFG $*"
while true; do
    sleep 120
    if [ -f /workspace/autostop.fired ] || grep -q "deadline" /workspace/autostop.log 2>/dev/null; then
        echo "$(date) autostop fired; watchdog exits"; exit 0
    fi
    pgrep -f "train/train.py" >/dev/null && continue
    n=$((n + 1))
    if [ "$n" -gt "$MAX_RESTARTS" ]; then echo "$(date) trainer died $n times; giving up"; exit 1; fi
    echo "$(date) trainer not running: restart $n"
    tmux kill-session -t "${PTCG_SESSION:-ptcg}" 2>/dev/null
    bash tools/vast/run.sh start "$CFG" "$@" </dev/null
done
