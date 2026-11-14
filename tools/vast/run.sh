#!/usr/bin/env bash
# Start / watch / stop a training run on the box, detached from the SSH session (tmux, else nohup).
# The trainer resumes from py/python/train/runs/<name>/latest.pt automatically (pass --fresh to ignore it).
#
#     bash tools/vast/run.sh start [config.yaml] [train.py args...]   # default config: configs/vast_4090.yaml
#     bash tools/vast/run.sh status            # last log lines, eval.csv tail, GPU
#     bash tools/vast/run.sh attach            # tmux attach (detach again with Ctrl-b d)
#     bash tools/vast/run.sh stop              # Ctrl-C: the trainer finishes its update, saves latest.pt, exits
#
# Examples:
#     bash tools/vast/run.sh start py/python/train/configs/vast_h100.yaml
#     bash tools/vast/run.sh start py/python/train/configs/vast_4090.yaml --set ppo.minibatch=1024 optim.lr=5e-4
# Logs: py/python/train/runs/<name>/stdout.log (appended across restarts) + train.csv / eval.csv.
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
SESSION="${PTCG_SESSION:-ptcg}"
PYTHON="${PYTHON:-$( [ -x /venv/main/bin/python ] && echo /venv/main/bin/python || command -v python 2>/dev/null || command -v python3)}"  # the vast image venv first: a detached start has no venv on PATH
cmd="${1:-status}"; shift || true

run_name() {  # name: from the config (or --name in the args)
    local cfg="$1"; shift
    local prev="" a
    for a in "$@"; do [ "$prev" = "--name" ] && { echo "$a"; return; }; prev="$a"; done
    sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$cfg" | head -1
}

case "$cmd" in
start)
    cfg="${1:-py/python/train/configs/vast_4090.yaml}"; shift || true
    [ -f "$cfg" ] || { echo "no config $cfg" >&2; exit 1; }
    [ -f py/ptcg_py.abi3.so ] || [ -f py/ptcg_py.so ] || { echo "bindings not built: bash tools/vast/setup.sh" >&2; exit 1; }
    name="$(run_name "$cfg" "$@")"
    rundir="py/python/train/runs/$name"
    mkdir -p "$rundir"
    # shellcheck source=threads.sh
    source tools/vast/threads.sh
    [ -f "$rundir/latest.pt" ] && echo "resuming $rundir/latest.pt" || echo "no $rundir/latest.pt: fresh run (BC warm start first)"
    q() { printf '%q ' "$@"; }
    line="cd $(q "$REPO") && export RAYON_NUM_THREADS=$RAYON_NUM_THREADS OMP_NUM_THREADS=$OMP_NUM_THREADS MKL_NUM_THREADS=$MKL_NUM_THREADS PYTHONUNBUFFERED=1 && "
    line+="$(q "$PYTHON" -I py/python/train/train.py --config "$cfg" "$@")>> $(q "$rundir/stdout.log") 2>&1; echo \"[exit \$?] \$(date)\" >> $(q "$rundir/stdout.log")"
    echo "==== start $(date) : $cfg $* ====" >> "$rundir/stdout.log"
    if command -v tmux >/dev/null; then
        tmux has-session -t "$SESSION" 2>/dev/null && { echo "tmux session '$SESSION' exists (a run is going?): run.sh status / stop first" >&2; exit 1; }
        tmux new-session -d -s "$SESSION" "bash -c $(q "$line"); bash"
        echo "started in tmux session '$SESSION'"
    else
        nohup bash -c "$line" >/dev/null 2>&1 &
        echo $! > "$rundir/run.pid"
        echo "started with nohup, pid $(cat "$rundir/run.pid")"
    fi
    echo "log: $rundir/stdout.log   (bash tools/vast/run.sh status)"
    ;;
status)
    latest="$(ls -td py/python/train/runs/*/ 2>/dev/null | head -1 || true)"  # most recently written run
    [ -n "$latest" ] || { echo "no runs yet"; exit 0; }
    echo "== $latest"; tail -n "${LINES_N:-15}" "$latest/stdout.log" 2>/dev/null || true
    [ -f "$latest/eval.csv" ] && { echo "== eval.csv (last 4)"; tail -4 "$latest/eval.csv"; }
    ls -la "$latest"/*.pt 2>/dev/null || true
    command -v nvidia-smi >/dev/null && nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw --format=csv,noheader || true
    ;;
attach)
    exec tmux attach -t "$SESSION"
    ;;
stop)
    if command -v tmux >/dev/null && tmux has-session -t "$SESSION" 2>/dev/null; then
        tmux send-keys -t "$SESSION" C-c
        echo "sent Ctrl-C: the trainer saves latest.pt after this update (can take a minute); then: tmux kill-session -t $SESSION"
    else
        for f in py/python/train/runs/*/run.pid; do
            [ -f "$f" ] || continue
            pkill -INT -f "py/python/train/train.py" && echo "sent SIGINT to train.py" ; rm -f "$f"
        done
    fi
    ;;
*)
    sed -n '2,13p' "$0"; exit 1 ;;
esac
