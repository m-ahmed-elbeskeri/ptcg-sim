#!/usr/bin/env bash
# Run on YOUR PC (Git Bash / WSL / Linux / macOS): copy runs back from the vast box, or push a checkpoint to it.
#
#     bash tools/vast/sync.sh pull HOST PORT [run_name ...]   # default: every run except vast_selftest
#     bash tools/vast/sync.sh push-ckpt HOST PORT LOCAL.pt RUN_NAME   # -> runs/RUN_NAME/latest.pt on the box
#
# HOST / PORT: from the vast "Connect" button (ssh -p PORT root@HOST). Env: REMOTE_REPO (default
# /workspace/PokemonTCG), DEST (default: this repo's py/python/train/runs), FILES (default: logs, csvs,
# config, latest.pt + best.pt; FILES=all also takes prev.pt).
# Pulled into DEST/<run_name>/ -- vast run names (vast_4090, vast_h100) never clash with local ones (long).
set -euo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cmd="${1:-}"; HOST="${2:-}"; PORT="${3:-}"
[ -n "$cmd" ] && [ -n "$HOST" ] && [ -n "$PORT" ] || { sed -n '2,10p' "$0"; exit 1; }
shift 3
REMOTE_REPO="${REMOTE_REPO:-/workspace/PokemonTCG}"
RRUNS="$REMOTE_REPO/py/python/train/runs"
DEST="${DEST:-$REPO/py/python/train/runs}"
SSH=(ssh -p "$PORT" -o ServerAliveInterval=30 "root@$HOST")

case "$cmd" in
pull)
    names=("$@")
    if [ ${#names[@]} -eq 0 ]; then
        mapfile -t names < <("${SSH[@]}" "ls -1 '$RRUNS' 2>/dev/null" | tr -d '\r' | grep -v '^vast_selftest$' || true)
    fi
    [ ${#names[@]} -gt 0 ] || { echo "no runs on the box under $RRUNS"; exit 0; }
    for n in "${names[@]}"; do
        mkdir -p "$DEST/$n"
        echo "== $n -> $DEST/$n"
        if command -v rsync >/dev/null; then
            inc=(--include='*.csv' --include='*.log' --include='config.json' --include='latest.pt' --include='best.pt')
            [ "${FILES:-}" = all ] && inc+=(--include='prev.pt')
            rsync -av --partial -e "ssh -p $PORT" "${inc[@]}" --exclude='*' "root@$HOST:$RRUNS/$n/" "$DEST/$n/"
        else
            # Git Bash has no rsync: scp the files one by one (each checkpoint is written atomically on the box)
            files="train.csv eval.csv stdout.log config.json latest.pt best.pt"
            [ "${FILES:-}" = all ] && files="$files prev.pt"
            for f in $files; do
                "${SSH[@]}" "test -f '$RRUNS/$n/$f'" && scp -P "$PORT" "root@$HOST:$RRUNS/$n/$f" "$DEST/$n/$f.part" && mv -f "$DEST/$n/$f.part" "$DEST/$n/$f" && echo "  $f"
            done
        fi
    done
    ;;
push-ckpt)
    src="${1:?local checkpoint .pt}"; name="${2:?run name on the box, e.g. vast_4090}"
    [ -f "$src" ] || { echo "no $src" >&2; exit 1; }
    "${SSH[@]}" "mkdir -p '$RRUNS/$name' && test ! -f '$RRUNS/$name/latest.pt'" \
        || { echo "$RRUNS/$name/latest.pt already exists on the box (or ssh failed): not overwriting" >&2; exit 1; }
    scp -P "$PORT" "$src" "root@$HOST:$RRUNS/$name/latest.pt"
    echo "pushed $src -> $RRUNS/$name/latest.pt; start it with: bash tools/vast/run.sh start <config with name: $name>"
    ;;
*)
    sed -n '2,10p' "$0"; exit 1 ;;
esac
