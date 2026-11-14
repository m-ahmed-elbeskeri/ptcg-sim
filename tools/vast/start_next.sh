#!/usr/bin/env bash
# One command for the vast_next run on a rented box: trainer + 3 exploiters (main, Crustle, pilot) + watchdog +
# autostop, all detached. See py/README.md "Next run (vast_next)".
#
#     bash tools/vast/start_next.sh [HOURS]          # default 23.5 h until autostop stops the instance
#     bash tools/vast/start_next.sh status           # trainer + exploiters: last log lines, GPU
#     bash tools/vast/start_next.sh stop             # Ctrl-C everything (each saves its latest.pt)
#     bash tools/vast/start_next.sh exploiter CFG    # (re)start one exploiter (used by watchdog.sh)
#
# Resume: if runs/vast_next/latest.pt is missing, $RESUME_FROM (default runs/vast_4090/latest.pt) is copied in
# first (never overwritten). Without either the trainer starts fresh (BC warm start).
# Cores: the trainer's env pool gets half the usable cores, each exploiter a sixth (RAYON_NUM_THREADS);
# override with TRAIN_CORES / EXP_CORES. NO_AUTOSTOP=1 skips autostop (e.g. no CONTAINER_API_KEY), NO_EXPLOITERS=1
# starts the trainer + watchdog only.
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
PYTHON="${PYTHON:-$( [ -x /venv/main/bin/python ] && echo /venv/main/bin/python || command -v python 2>/dev/null || command -v python3)}"  # the vast image venv first: a detached start has no venv on PATH
CFG="${CFG:-py/python/train/configs/vast_next.yaml}"
EXP_CFGS="${EXP_CFGS:-py/python/train/configs/exploit_next_main.yaml py/python/train/configs/exploit_next_crustle.yaml py/python/train/configs/exploit_next_pilot.yaml}"
RUNS=py/python/train/runs
LOGDIR="${LOGDIR:-/workspace}"
[ -d "$LOGDIR" ] || LOGDIR="$REPO"

cfg_name() { sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$1" | head -1; }
# shellcheck source=threads.sh
source tools/vast/threads.sh >/dev/null
TRAIN_CORES="${TRAIN_CORES:-$(( PTCG_CORES / 2 > 4 ? PTCG_CORES / 2 : 4 ))}"
EXP_CORES="${EXP_CORES:-$(( PTCG_CORES / 6 > 2 ? PTCG_CORES / 6 : 2 ))}"

start_exploiter() {  # CFG: tmux session x_<name>, log runs/<name>/stdout.log; exploit.py resumes runs/<name>/latest.pt
    local cfg="$1" name sess line
    name="$(cfg_name "$cfg")"; sess="x_$name"
    mkdir -p "$RUNS/$name"
    if tmux has-session -t "$sess" 2>/dev/null; then
        pgrep -f "exploit.py --config $cfg" >/dev/null && { echo "exploiter $name already running"; return 0; }
        tmux kill-session -t "$sess"
    fi
    line="cd $(printf '%q' "$REPO") && export RAYON_NUM_THREADS=$EXP_CORES OMP_NUM_THREADS=2 MKL_NUM_THREADS=2 PYTHONUNBUFFERED=1 && "
    line+="$(printf '%q ' "$PYTHON" -I py/python/train/exploit.py --config "$cfg")>> $(printf '%q' "$RUNS/$name/stdout.log") 2>&1; "
    line+="echo \"[exit \$?] \$(date)\" >> $(printf '%q' "$RUNS/$name/stdout.log")"
    echo "==== start $(date) : $cfg ====" >> "$RUNS/$name/stdout.log"
    tmux new-session -d -s "$sess" "bash -c $(printf '%q' "$line"); bash"
    echo "exploiter $name started (tmux $sess, $EXP_CORES env threads, log $RUNS/$name/stdout.log)"
}

cmd="${1:-all}"
case "$cmd" in
exploiter)
    start_exploiter "$2" ;;
status)
    bash tools/vast/run.sh status || true
    for c in $EXP_CFGS; do n="$(cfg_name "$c")"; echo "== exploiter $n"; tail -n 3 "$RUNS/$n/stdout.log" 2>/dev/null || true; done
    tail -n 3 "$RUNS/$(cfg_name "$CFG")/behaviour.csv" 2>/dev/null || true
    ;;
stop)
    touch "$LOGDIR/autostop.fired"   # keeps watchdog.sh from restarting anything
    bash tools/vast/run.sh stop || true
    for s in $(tmux ls -F '#S' 2>/dev/null | grep -E '^(x_|exp)' || true); do tmux send-keys -t "$s" C-c; done
    echo "sent Ctrl-C to the trainer and the exploiters (each saves latest.pt); rm $LOGDIR/autostop.fired before restarting"
    ;;
all|[0-9]*)
    HOURS="${1:-23.5}"; [ "$cmd" = all ] && HOURS="${2:-23.5}"
    command -v tmux >/dev/null || { echo "tmux missing: bash tools/vast/setup.sh" >&2; exit 1; }
    [ -f py/ptcg_py.abi3.so ] || [ -f py/ptcg_py.so ] || { echo "bindings not built: bash tools/vast/setup.sh" >&2; exit 1; }
    ls -d decks/real/jp* >/dev/null 2>&1 || echo "WARNING: no decks/real/jp* lists: rebuild the pool (python -I tools/build_pool.py) or ship it with PACK_DATA=1" >&2
    name="$(cfg_name "$CFG")"
    mkdir -p "$RUNS/$name"
    RESUME_FROM="${RESUME_FROM:-$RUNS/vast_4090/latest.pt}"
    if [ ! -f "$RUNS/$name/latest.pt" ] && [ -f "$RESUME_FROM" ]; then
        cp -n "$RESUME_FROM" "$RUNS/$name/latest.pt"
        echo "copied $RESUME_FROM -> $RUNS/$name/latest.pt (resume)"
    fi
    rm -f "$LOGDIR/autostop.fired"
    RAYON_NUM_THREADS="$TRAIN_CORES" bash tools/vast/run.sh start "$CFG"
    if [ -z "${NO_EXPLOITERS:-}" ]; then
        for _ in $(seq 1 30); do [ -f "$RUNS/$name/latest.pt" ] && break; sleep 20; done   # a fresh run: wait for BC's first save
        for c in $EXP_CFGS; do start_exploiter "$c"; done
        export WATCH_EXPLOITERS="$EXP_CFGS"
    fi
    RAYON_NUM_THREADS="$TRAIN_CORES" nohup bash tools/vast/watchdog.sh "$CFG" > "$LOGDIR/watchdog.log" 2>&1 &
    echo "watchdog pid $! (log $LOGDIR/watchdog.log)"
    if [ -z "${NO_AUTOSTOP:-}" ]; then
        nohup bash tools/vast/autostop.sh "$HOURS" > "$LOGDIR/autostop.log" 2>&1 &
        echo "autostop in $HOURS h, pid $! (log $LOGDIR/autostop.log)"
    fi
    echo "cores $PTCG_CORES: trainer $TRAIN_CORES env threads, exploiters $EXP_CORES each.  bash tools/vast/start_next.sh status"
    ;;
*)
    sed -n '2,15p' "$0"; exit 1 ;;
esac
