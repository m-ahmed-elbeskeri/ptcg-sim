#!/usr/bin/env bash
# Run day 6 on the SAME box right after day 6 (copy of chain_day6.sh). Can be started detached at ANY point of day 6:
# it first waits for day 6's phase C (the builder, cotrain.py) to be running, so day 6's phase A, h2h + gate and
# phase B finish under day.sh as usual:
#     nohup setsid bash /workspace/day6_stage/tools/vast/chain_day6.sh > /workspace/chain_day6.log 2>&1 &
# 1. ends day 5's day.sh (kill -9: no trap runs, so it never reaches stop_instance) and its autostop backstop NOW; the
#    builder (cotrain.py) is its own process and keeps running -- no race with day.sh's end-of-day stop;
# 2. waits for cotrain.py to exit, then writes day 5's built report + day summary (the steps day.sh would have run);
# 3. keeps day 5's logs in /workspace/day5_logs/, copies the staged day 6 files (/workspace/day6_stage, repo layout)
#    over the repo, freezes day 5's gated checkpoint (runs/vast_next4/day_snapshot.pt) as runs/vast_next4/day5.pt,
#    runs start_day6.sh.
# If anything fails before day 6 starts, a 30-minute autostop is armed so an idle box does not keep billing.
set -uo pipefail
W=/workspace; REPO=$W/PokemonTCG; STAGE=$W/day6_stage; LOG=$W/day.log
say() { echo "[$(date -u '+%F %T')] chain_day6: $*" | tee -a "$LOG"; }
started=0
fallback() {
    [ "$started" = 1 ] && return
    say "ERROR: chain stopped before day 6 started: arming a 30 min autostop"
    cd "$REPO" && nohup bash tools/vast/autostop.sh 0.5 > $W/autostop.log 2>&1 &
}
trap fallback EXIT
st() { sed -n "s/^$1=//p" $W/day.state 2>/dev/null | tail -1; }

say "waiting for day 5's phase C (the builder) to start"
until grep -q '^B_DONE=' $W/day.state 2>/dev/null && pgrep -f "deckbuild/(cotrain|build).py" >/dev/null; do sleep 60; done
say "day 5 phase C running"
dp="$(cat $W/day.pid 2>/dev/null)"
if [ -n "$dp" ] && kill -0 "$dp" 2>/dev/null; then
    kill -9 "$dp" && say "ended day 5's day.sh (pid $dp) so it cannot stop the instance; the builder keeps running"
fi
bp="$(st BACKSTOP_PID)"; [ -n "$bp" ] && kill "$bp" 2>/dev/null
pkill -f "tools/vast/autostop.sh" 2>/dev/null && say "  stopped day 5's autostop backstop"

say "waiting for day 5's builder (cotrain.py) to finish"
while pgrep -f "deckbuild/(cotrain|build).py" >/dev/null; do sleep 30; done
say "day 5 builder done"
cd "$REPO"
P=/venv/main/bin/python; [ -x $P ] || P=python3
TAG="$(st TAG)"; V="$(st B_VERDICT)"; EX="$(st C_EXCLUDE)"
[ -f "decks/built/$TAG/${TAG}_final/report.md" ] || say "  WARN no final build report decks/built/$TAG/${TAG}_final/report.md"
$P -I tools/vast/day_summary.py builtreport --tag "$TAG" --verdict "${V:-NONE}" --exclude "${EX:-[]}" >> $W/day_C.log 2>&1 \
    && say "  wrote decks/built/$TAG/report.md" || say "  WARN built report failed"
echo "C_DONE=$(date +%s)" >> $W/day.state
$P -I tools/vast/day_summary.py summary --state $W/day.state --log "$LOG" --out $W/day_summary.md --run py/python/train/runs/vast_next4 \
    --rotation $W/day_rotation.log --distill-dir py/python/train/runs/distill/vast_next4 >> "$LOG" 2>&1 \
    && say "  wrote $W/day_summary.md (day 5)" || say "  WARN day 5 summary failed"
tmux kill-session -t day 2>/dev/null
# a new session inherits the tmux SERVER's environment, not start_day6.sh's exports: start from a fresh server
tmux ls >/dev/null 2>&1 && { say "  other tmux sessions: $(tmux ls 2>&1 | tr '\n' ' ')- killing the server"; tmux kill-server; }
mkdir -p $W/day5_logs && cp -a $W/day*.log $W/day_summary.md $W/day.state $W/day_*.jsonl $W/day5_logs/ 2>/dev/null
say "  day 5 logs kept in $W/day5_logs"
[ -d "$STAGE" ] && cp -a "$STAGE"/. "$REPO"/ && say "  day 6 files copied from $STAGE"
cp -n py/python/train/runs/vast_next4/day_snapshot.pt py/python/train/runs/vast_next4/day5.pt \
    && say "  froze day 5's gated checkpoint -> runs/vast_next4/day5.pt"
say "starting day 6"
bash tools/vast/start_day6.sh 23.2 && started=1
say "start_day6.sh exit $? (started=$started)"
