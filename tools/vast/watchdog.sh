#!/usr/bin/env bash
# Restart the trainer (resuming latest.pt) if it exits before the auto-stop deadline, so a crash at night
# doesn't leave a paid GPU idle. Gives up after MAX_RESTARTS within the run (a crash loop is a real bug).
# With WATCH_EXPLOITERS="cfg1.yaml cfg2.yaml ..." (set by start_next.sh) it also restarts any of those exploit.py
# processes that died (tools/vast/start_next.sh exploiter CFG; they resume their own latest.pt), each up to
# MAX_RESTARTS times. Unset: the trainer only, as before.
#
#     nohup bash tools/vast/watchdog.sh CONFIG [train.py args...] > /workspace/watchdog.log 2>&1 &
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
CFG="$1"; shift
MAX_RESTARTS="${MAX_RESTARTS:-5}"
n=0
declare -A xn
echo "$(date) watchdog on: $CFG $* ${WATCH_EXPLOITERS:+(exploiters: $WATCH_EXPLOITERS)}"
while true; do
    sleep 120
    if [ -f /workspace/autostop.fired ] || grep -q "deadline" /workspace/autostop.log 2>/dev/null; then
        echo "$(date) autostop fired; watchdog exits"; exit 0
    fi
    for x in ${WATCH_EXPLOITERS:-}; do
        pgrep -f "exploit.py --config $x" >/dev/null && continue
        xn[$x]=$(( ${xn[$x]:-0} + 1 ))
        if [ "${xn[$x]}" -gt "$MAX_RESTARTS" ]; then
            [ "${xn[$x]}" -eq $((MAX_RESTARTS + 1)) ] && echo "$(date) exploiter $x died ${xn[$x]} times; no more restarts"
            continue
        fi
        echo "$(date) exploiter $x not running: restart ${xn[$x]}"
        bash tools/vast/start_next.sh exploiter "$x" </dev/null
    done
    pgrep -f "train/train.py" >/dev/null && continue
    n=$((n + 1))
    if [ "$n" -gt "$MAX_RESTARTS" ]; then echo "$(date) trainer died $n times; giving up"; exit 1; fi
    echo "$(date) trainer not running: restart $n"
    tmux kill-session -t "${PTCG_SESSION:-ptcg}" 2>/dev/null
    bash tools/vast/run.sh start "$CFG" "$@" </dev/null
done
