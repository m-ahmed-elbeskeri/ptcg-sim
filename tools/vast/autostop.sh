#!/usr/bin/env bash
# Stop billing on a vast.ai box after a fixed time, even if nobody is watching.
# At the deadline: Ctrl-C the trainer (run.sh stop: it finishes its update and saves latest.pt), stop the
# exploiter tmux session, wait for both to exit, then STOP the instance (not destroy: the disk with all
# checkpoints survives, billing drops to storage only). Uses the per-instance CONTAINER_API_KEY that vast.ai
# injects into every container (it can only manage this one instance).
#
#     nohup bash tools/vast/autostop.sh 23.5 > /workspace/autostop.log 2>&1 &     # hours from now
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
HOURS="${1:-23.5}"
PYTHON="${PYTHON:-$( [ -x /venv/main/bin/python ] && echo /venv/main/bin/python || command -v python 2>/dev/null || command -v python3)}"  # the vast image venv first: a detached start has no venv on PATH
secs=$("$PYTHON" -c "print(int(float('$HOURS')*3600))")
echo "$(date) autostop armed: stop in $HOURS h ($secs s)"
: "${CONTAINER_ID:?CONTAINER_ID not set}" "${CONTAINER_API_KEY:?CONTAINER_API_KEY not set}"
command -v vastai >/dev/null || "$PYTHON" -m pip install -q vastai
sleep "$secs"
echo "$(date) deadline: stopping training"
touch /workspace/autostop.fired   # tells watchdog.sh not to restart the trainer
bash tools/vast/run.sh stop || true
tmux send-keys -t exp C-c 2>/dev/null || true
for s in $(tmux ls -F '#S' 2>/dev/null | grep '^x_' || true); do tmux send-keys -t "$s" C-c; done  # start_next.sh exploiters
for _ in $(seq 1 60); do   # up to 10 min for the final save
    pgrep -f "train/(train|exploit).py" >/dev/null || break
    sleep 10
done
pgrep -f "train/(train|exploit).py" && echo "$(date) trainer still running after 10 min; stopping anyway"
sync
echo "$(date) stopping instance $CONTAINER_ID"
vastai stop instance "$CONTAINER_ID" --api-key "$CONTAINER_API_KEY" || "$PYTHON" -m vastai stop instance "$CONTAINER_ID" --api-key "$CONTAINER_API_KEY"
