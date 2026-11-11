#!/usr/bin/env bash
# One screen of status for tools/vast/day.sh: phase, elapsed / remaining (day and phase), latest eval, children, GPU,
# recent errors. Read-only; safe any time.     bash tools/vast/day_status.sh   (or: bash tools/vast/day.sh status)
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
LOGDIR="${LOGDIR:-/workspace}"
[ -d "$LOGDIR" ] || LOGDIR="$REPO"
STATE="$LOGDIR/day.state"; LOG="$LOGDIR/day.log"
CFG="${CFG:-py/python/train/configs/vast_next2.yaml}"
NAME="$(sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$CFG" | head -1)"
RUN="py/python/train/runs/$NAME"
[ -f "$STATE" ] || { echo "no $STATE: day.sh has not started (bash tools/vast/day.sh start 23.5)"; exit 0; }
g() { sed -n "s/^$1=//p" "$STATE" | tail -1; }
hm() { local s=$1 m=""; [ "$s" -lt 0 ] && { s=$(( -s )); m="-"; }; printf '%s%dh%02dm' "$m" $((s / 3600)) $((s % 3600 / 60)); }
alive() { local p; p="$(cat "$1" 2>/dev/null)"; [ -n "$p" ] && kill -0 "$p" 2>/dev/null && echo up || echo down; }
now=$(date +%s); T0=$(g T0); END=$(g END)
if [ -n "$(g DONE)" ]; then phase="DONE"; pend=$END
elif [ -n "$(g C_DONE)" ]; then phase="FINAL (summary / stop)"; pend=$END
elif [ -n "$(g B_DONE)" ]; then phase="C deck builder"; pend=$(g C_END)
elif [ -n "$(g A_DONE)" ]; then phase="B meta check"; pend=$(g B_END)
else phase="A training"; pend=$(g A_END); fi
runner="down"; p="$(cat "$LOGDIR/day.pid" 2>/dev/null)"; [ -n "$p" ] && kill -0 "$p" 2>/dev/null && runner="up (pid $p)"
echo "== day.sh $runner   phase: $phase   tag: $(g TAG)   meta check: $(g B_VERDICT)"
echo "   day: elapsed $(hm $((now - T0))) of $(g HOURS) h, remaining $(hm $((END - now)))   phase remaining $(hm $((pend - now)))"
echo "   ends: A $(date -d "@$(g A_END)" +%H:%M 2>/dev/null)  B $(date -d "@$(g B_END)" +%H:%M 2>/dev/null)  C $(date -d "@$(g C_END)" +%H:%M 2>/dev/null)  stop $(date -d "@$END" +%H:%M 2>/dev/null)"
echo "== children: trainer $(alive "$LOGDIR/day_trainer.pid"), distill $( [ "$(g DISTILL_ON)" = 1 ] && alive "$LOGDIR/day_distill.pid" || echo off)$(for f in "$LOGDIR"/day_x_*.pid; do [ -f "$f" ] && printf ', %s %s' "$(basename "$f" .pid | sed 's/^day_x_//')" "$(alive "$f")"; done)"
if [ -f "$RUN/eval.csv" ]; then
    echo "== latest eval ($RUN/eval.csv)"
    tail -n 3 "$RUN/eval.csv" | awk -F, '{printf "   %-8s u%-6s %-10s win %.3f [%.3f-%.3f]\n", $1, $3, $6, $7, $8, $9}'
fi
[ -f "$RUN/train.csv" ] && tail -n 1 "$RUN/train.csv" | awk -F, '{printf "   train.csv: update %s, sps %s\n", $2, $5}'
[ -f "$RUN/behaviour.csv" ] && { echo "== behaviour.csv (last)"; tail -n 1 "$RUN/behaviour.csv" | cut -c1-200 | sed 's/^/   /'; }
if [ -f "$LOGDIR/day_rotation.log" ]; then
    echo "== exploiter rotation (one at a time; $LOGDIR/day_rotation.log)"
    grep -v '\] sps trainer' "$LOGDIR/day_rotation.log" | tail -n 2 | cut -c1-200 | sed 's/^/   /'
    grep '\] sps trainer' "$LOGDIR/day_rotation.log" | tail -n 1 | cut -c1-200 | sed 's/^/   /'
fi
PY="$(command -v python3 2>/dev/null || command -v python)"
pg="$(g PILOT_PRE)"; [ -n "$pg" ] && [ -f "$pg" ] && echo "== pilot gap ($pg): $("$PY" -I -c "import json, sys; d = json.load(open(sys.argv[1], encoding='utf-8')); print('distill ' + (', '.join(x['archetype'] + '=' + str(x['weight']) for x in d['decks']) or 'none') + '; exploiter targets ' + (', '.join(x['archetype'] for x in d['exploiter_targets']) or 'none'))" "$pg" 2>/dev/null)"
case "$phase" in
B*) echo "== phase B log"; tail -n 4 "$LOGDIR/day_B.log" 2>/dev/null | cut -c1-160 | sed 's/^/   /' ;;
C*) echo "== phase C log"; grep -E '^\[cotrain|gen [0-9]+|^\[[0-9:]+\] (gen|final|verify|report)' "$LOGDIR/day_C.log" 2>/dev/null | tail -n 4 | cut -c1-160 | sed 's/^/   /' ;;
A*) echo "== trainer log"; tail -n 2 "$RUN/stdout.log" 2>/dev/null | cut -c1-160 | sed 's/^/   /' ;;
esac
command -v nvidia-smi >/dev/null && { echo "== GPU"; nvidia-smi --query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu,power.draw --format=csv,noheader | sed 's/^/   /'; }
echo "== disk: $(df -h "$REPO" 2>/dev/null | awk 'NR==2 {print $4 " free of " $2}')"
n=$(grep -c -E 'ERROR|WARN' "$LOG" 2>/dev/null); echo "== errors / warnings in day.log: ${n:-0}"
grep -E 'ERROR|WARN' "$LOG" 2>/dev/null | tail -n 4 | cut -c1-180 | sed 's/^/   /'
echo "== last markers"; grep -E '=====|#####|META_CHECK' "$LOG" 2>/dev/null | tail -n 3 | cut -c1-180 | sed 's/^/   /'
