#!/usr/bin/env bash
# One unattended day on a rented box: train -> meta check -> deck builder co-training -> summary -> STOP the instance.
#
#     bash tools/vast/day.sh start [TOTAL_HOURS]   # default 23.5; detached (tmux session "day", else nohup); returns
#     bash tools/vast/day.sh status                # one screen: phase, elapsed / remaining, eval, GPU, errors
#     bash tools/vast/day.sh stop                  # abort: clean-stop every child, NO instance stop (rm day.state to restart)
#     bash tools/vast/day.sh run [TOTAL_HOURS]     # foreground (what `start` runs)
#
# Wall-clock plan, fixed at the first start and kept in $LOGDIR/day.state (a restarted day.sh resumes the plan and
# skips finished phases; FRESH_DAY=1 discards it). First, the pre-step: tools/refresh_meta.sh (NO_FETCH=1 skips the
# downloads) refreshes the Limitless online fields, online / JP / international decklists (when the card database is
# on the box), build_pool, the meta-weighted deal (configs/meta_weights.json), then tools/pilot_gap.py on the newest
# meta check available (decks/meta_check/**/games_net.npz, e.g. the vast_next_u* folder pulled from the last day;
# PILOT_MC overrides) -> decks/pilot_gap.json (+ .md): the decks the distill worker plays. Failures keep old files.
# With T = TOTAL_HOURS from the start:
#   Phase A  [0, A_FRAC*T)            vast_next2 training, resumed from runs/<name>/latest.pt or $RESUME_FROM:
#                                     - the trainer (league exploiter dir seeded with the newest EXP_SEED_N snapshots
#                                       of EXP_SEED_FROM when empty);
#                                     - the search-distillation worker ($DISTILL_WORKER --decks decks/pilot_gap.json
#                                       --gpu-duty $DISTILL_DUTY, output $DISTILL_DIR = the trainer's distill.dir) when
#                                       the worker file + a non-empty decks file exist and DISTILL != 0; restarted if it
#                                       dies (MAX_TRIES);
#                                     - ONE exploiter at a time, rotating through EXP_CFGS (main -> crustle -> pilot ->
#                                       main ...) every EXP_ROTATION_MIN minutes with a clean STOP between (each resumes
#                                       its own latest.pt; its snapshots keep accumulating for the main's league), CUDA
#                                       graphs on when the GPU has >= EXP_GRAPHS_MIN_FREE_MB free at its start
#                                       (EXP_GRAPHS=auto|1|0). Timeline + trainer sps per slot: $LOGDIR/day_rotation.log.
#                                     STOP_GRACE_MIN before its end every child gets a clean stop (STOP file + SIGINT:
#                                     finish the update, save latest.pt), then is killed if still alive at the phase end.
#   Phase B  [A_end, A_end+B_FRAC*T)  meta_check.py on a frozen copy of the newest checkpoint: net round robin (16
#                                     international archetypes + the most-played JP Mega Kangaskhan ex archetypes),
#                                     ISMCTS on the top 6 + Crustle / Slowking / Honchkrow, report + verdict (real
#                                     match WR from the online fields when present, else top-8 share) ->
#                                     decks/meta_check/<tag>/report.md with a PASS/FAIL line against the pass bar.
#   Phase C  [B_end, T - SAFETY_MIN)  cotrain.py: COTRAIN_ROUNDS x (build with the newest ckpt, export, PPO with the
#                                     built decks) then a final build -> decks/built/<tag>/ (+ report.md). The field is
#                                     the real online meta (decks/limitless_online/meta.json shares, nothing excluded,
#                                     builder elites <= 25%); the final build verifies its top decks + seeds + the best
#                                     meta lists with the newest ckpt AND $VERIFY_PILOT2 (default $RESUME_FROM), raw net
#                                     and ISMCTS, time-boxed to C's end. If B failed, the flagged archetypes are only
#                                     flagged in the reports (no longer excluded: exclusion inflated the results).
#                                     Split of C: FINAL_FRAC (0.35) for the final build, of which 1/(1+FINAL_OVH) search
#                                     and the rest final evaluation + verification; the rest = the co-training rounds.
#   Final    write $LOGDIR/day_summary.md, then stop the instance (vastai stop instance $CONTAINER_ID with
#            $CONTAINER_API_KEY -- never destroy). Without CONTAINER_ID (or NO_STOP=1) the stop is only logged.
#   Backstop with CONTAINER_ID set, autostop.sh is armed for T + 10 min, in case day.sh itself dies.
# Every phase step retries (resuming its own outputs) up to MAX_TRIES times while its deadline allows.
#
#   After B  tools/pilot_gap.py on the new meta check -> decks/meta_check/<tag>/pilot_gap.{json,md} (report; the next
#            day's pre-step picks it up as the newest meta check).
#   Summary  adds the pilot-gap tables (pre-day + after B), distill stats, the exploiter rotation log, compile lines.
#
# Env knobs: LOGDIR (/workspace, else the repo), CFG (vast_next2.yaml), EXP_CFGS (the rotation order), RESUME_FROM
# (default runs/vast_next/latest.pt), A_FRAC (0.58), B_FRAC (0.075), SAFETY_MIN (20), STOP_GRACE_MIN (10), MAX_TRIES (3),
# POLL (60 s), NO_EXPLOITERS=1, NO_STOP=1, NO_FETCH=1 (pre-step without downloads: pilot gap only), PILOT_MC,
# EXP_ROTATION_MIN (120), EXP_STOP_WAIT (240 s), EXP_START_DELAY (300 s), EXP_GRAPHS (auto) / EXP_GRAPHS_MIN_FREE_MB
# (8000), EXP_DIR / EXP_SEED_FROM / EXP_SEED_N (6), DISTILL (1; 0 = off), DISTILL_WORKER, DISTILL_DECKS
# (decks/pilot_gap.json), DISTILL_DUTY (0.25), DISTILL_DIR (runs/distill/<name>), DISTILL_ARGS (default
# "--ckpt @CKPT@ --out @OUT@ --sims $DISTILL_SIMS", DISTILL_SIMS 128; @CKPT@ = the trainer's latest.pt, @OUT@ = DISTILL_DIR), TRAIN_CORES / EXP_CORES /
# DISTILL_CORES, TRAIN_SET / EXP_SET (extra --set overrides), MC_* / BUILD_* / COTRAIN_* (see below), SMOKE=1 (tiny
# sizes for a laptop test).
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
PYTHON="${PYTHON:-$( [ -x /venv/main/bin/python ] && echo /venv/main/bin/python || command -v python 2>/dev/null || command -v python3)}"  # the vast image venv first: a detached start has no venv on PATH
LOGDIR="${LOGDIR:-/workspace}"
[ -d "$LOGDIR" ] || LOGDIR="$REPO"
LOG="$LOGDIR/day.log"
STATE="$LOGDIR/day.state"
CFG="${CFG:-py/python/train/configs/vast_next2.yaml}"
EXP_CFGS="${EXP_CFGS:-py/python/train/configs/exploit_next2_main.yaml py/python/train/configs/exploit_next2_crustle.yaml py/python/train/configs/exploit_next2_pilot.yaml}"
RUNS=py/python/train/runs
# phase A: one rotating exploiter + the search-distillation worker beside the trainer
EXP_ROTATION_MIN="${EXP_ROTATION_MIN:-120}"; EXP_STOP_WAIT="${EXP_STOP_WAIT:-240}"; EXP_START_DELAY="${EXP_START_DELAY:-300}"
EXP_GRAPHS="${EXP_GRAPHS:-auto}"; EXP_GRAPHS_MIN_FREE_MB="${EXP_GRAPHS_MIN_FREE_MB:-8000}"
EXP_SEED_FROM="${EXP_SEED_FROM:-$RUNS/exploiters/vast_next}"; EXP_SEED_N="${EXP_SEED_N:-6}"
DISTILL="${DISTILL:-1}"; DISTILL_WORKER="${DISTILL_WORKER:-py/python/search/distill_worker.py}"
DISTILL_DECKS="${DISTILL_DECKS:-decks/pilot_gap.json}"; DISTILL_DUTY="${DISTILL_DUTY:-0.25}"
DISTILL_SIMS="${DISTILL_SIMS:-128}"   # 16-64 sims do not find Slowking's Seek Inspiration (distill-branch smoke)
DISTILL_ARGS="${DISTILL_ARGS:---ckpt @CKPT@ --out @OUT@ --sims $DISTILL_SIMS}"
A_FRAC="${A_FRAC:-0.58}"; B_FRAC="${B_FRAC:-0.075}"
# META_CHECK=1 runs phase B's round robin + verdict. Off by default since 2026-11-14 (the real-results comparison is
# confounded by player skill; to be reintroduced later): phase B then only freezes the checkpoint and its time goes to C.
META_CHECK="${META_CHECK:-0}"; [ "$META_CHECK" = 1 ] || B_FRAC=0
SAFETY_MIN="${SAFETY_MIN:-20}"; STOP_GRACE_MIN="${STOP_GRACE_MIN:-10}"
MAX_TRIES="${MAX_TRIES:-3}"; POLL="${POLL:-60}"
# Phase B (meta check) sizes for a 5090 + 16-64 cores; each play step is also bounded by --minutes and a timeout
MC_TOP="${MC_TOP:-16}"; MC_LISTS="${MC_LISTS:-3}"; MC_UNITS="${MC_UNITS:-48}"; MC_ENVS="${MC_ENVS:-1024}"
MC_JP="${MC_JP:-*Mega_Kangaskhan*}"; MC_JP_TOP="${MC_JP_TOP:-4}"
MC_S_TOP="${MC_S_TOP:-6}"; MC_S_LISTS="${MC_S_LISTS:-2}"; MC_S_UNITS="${MC_S_UNITS:-64}"; MC_S_ENVS="${MC_S_ENVS:-256}"
MC_S_INCLUDE="${MC_S_INCLUDE:-Crustle Slowking Rocket_s_Honchkrow}"
MC_S_PILOT="${MC_S_PILOT:-search:CKPT,mode=is,sims=32,leaves=4,batch=1024}"
MC_BOOT="${MC_BOOT:-2000}"
# ISMCTS worker processes (phase B search round robin + phase C final verification): ISMCTS is a Python tree loop, so one
# process drives ~3 cores; each worker gets MC_S_ENVS/SEARCH_PROCS envs (B) or arena.n_envs/SEARCH_PROCS (C). 0 = cores/3
SEARCH_PROCS="${SEARCH_PROCS:-0}"
# Phase C (deck builder): build config + overrides, rounds
BUILD_CFG="${BUILD_CFG:-py/python/deckbuild/configs/vast.json}"
BUILD_SET="${BUILD_SET:-}"
COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-2}"
COTRAIN_ROUND_SET="${COTRAIN_ROUND_SET:-final.units=32 verify.top=0}"
COTRAIN_TAIL="${COTRAIN_TAIL:-420}"   # seconds a train round needs after its PPO minutes (final eval, behaviour, saves)
FINAL_FRAC="${FINAL_FRAC:-0.35}"      # share of phase C for the final build (search + final evaluation + verification)
BUILD_OVH="${BUILD_OVH:-0.6}"         # round builds: final evaluation minutes per search minute
FINAL_OVH="${FINAL_OVH:-0.6}"         # final build: final evaluation + two-pilot / ISMCTS verification minutes per search minute
VERIFY_PILOT2="${VERIFY_PILOT2:-${RESUME_FROM:-}}"  # second verification pilot (older checkpoint); empty = newest only
TRAIN_SET="${TRAIN_SET:-}"; EXP_SET="${EXP_SET:-}"
if [ -n "${SMOKE:-}" ]; then  # laptop smoke test: tiny everything (4 GB GPU / 8 GB RAM)
    POLL="${POLL_SMOKE:-5}"
    TRAIN_SET="${TRAIN_SET:-} env.n_envs=32 ppo.minibatch=256 ppo.cuda_graphs=false eval.every=4 eval.games=16 eval.envs=16 eval.behaviour.games=2 eval.behaviour.envs=2 ckpt_every=2 league.exploiters.refresh=2"
    EXP_SET="${EXP_SET:-} env.n_envs=16 ppo.minibatch=128 ckpt_every=2 diag.games=0 gen.min_games=40 gen.window=40 gen.max_updates=6 gen.min_updates=0 gen.save_min=0.0"
    EXP_GRAPHS_MIN_FREE_MB="${EXP_GRAPHS_MIN_FREE_MB_SMOKE:-1200}"; EXP_START_DELAY="${EXP_START_DELAY_SMOKE:-20}"; EXP_STOP_WAIT=120
    DISTILL_SIMS="${DISTILL_SIMS_SMOKE:-8}"; DISTILL_ARGS="${DISTILL_ARGS_SMOKE:---ckpt @CKPT@ --out @OUT@ --sims $DISTILL_SIMS --envs 8 --batch 64}"
    MC_TOP=3; MC_LISTS=2; MC_UNITS=2; MC_ENVS=64; MC_JP_TOP=1
    MC_S_TOP=2; MC_S_LISTS=2; MC_S_UNITS=1; MC_S_ENVS=16; MC_S_INCLUDE="Crustle"
    MC_S_PILOT="search:CKPT,mode=is,sims=4,leaves=2,batch=64"; MC_BOOT=50; SEARCH_PROCS="${SEARCH_PROCS_SMOKE:-2}"
    BUILD_CFG=py/python/deckbuild/configs/smoke.json
    BUILD_SET="arena.n_envs=64 arena.max_batch=64 islands.human=1 islands.scratch=1 islands.init_pop=3 batch=2 batch_scratch=2 race.rounds=1 race.units=1 field.lists=1 field.max_archetypes=8 field.elites=1 field.nash_units=1 field.rescore_units=1 final.top=2 final.units=1 verify.top=1 verify.lists=1 verify.net_games=16 verify.search_games=4 verify.wave_games=4 verify.min_search_games=4 verify.search=search:CKPT,mode=is,sims=4,leaves=2,batch=64 log_every=10"
    COTRAIN_ROUNDS=1; COTRAIN_ROUND_SET="final.units=1 verify.top=0"; COTRAIN_TAIL=60
fi
NAME="$(sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$CFG" | head -1)"
cfg_name() { sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$1" | head -1; }
EXP_DIR="${EXP_DIR:-$RUNS/exploiters/$NAME}"        # = the config's league.exploiters.dir (runs/exploiters/<name>)
DISTILL_DIR="${DISTILL_DIR:-$RUNS/distill/$NAME}"
ROTLOG="$LOGDIR/day_rotation.log"

now() { date +%s; }
ts() { date '+%Y-%m-%d %H:%M:%S'; }
log() { echo "[$(ts)] $*" | tee -a "$LOG"; }
hms() { local s=$1; [ "$s" -lt 0 ] && s=0; printf '%dh%02dm' $((s / 3600)) $((s % 3600 / 60)); }
st_get() { [ -f "$STATE" ] && sed -n "s/^$1=//p" "$STATE" | tail -1; }
st_set() { echo "$1=$2" >> "$STATE"; }
have() { command -v "$1" >/dev/null 2>&1; }
use_tmux() { have tmux && [ -z "${DAY_NO_TMUX:-}" ]; }

# ------------------------------------------------------------------ child processes (tmux if present, else nohup)
# launch NAME LOGFILE PIDFILE cmd... : the child writes its bash pid to PIDFILE and "[exit N]" to LOGFILE when done.
launch() {
    local name="$1" logf="$2" pidf="$3"; shift 3
    local line
    line="cd $(printf '%q' "$REPO") && echo \$\$ > $(printf '%q' "$pidf") && export PYTHONUNBUFFERED=1 PYTORCH_CUDA_ALLOC_CONF=expandable_segments:True RAYON_NUM_THREADS=${RAYON_NUM_THREADS:-0} OMP_NUM_THREADS=${OMP_NUM_THREADS:-2} MKL_NUM_THREADS=${MKL_NUM_THREADS:-2} && "
    line+="$(printf '%q ' "$@")>> $(printf '%q' "$logf") 2>&1; echo \"[exit \$?] \$(date)\" >> $(printf '%q' "$logf")"
    echo "==== start $(date) (day.sh) : $* ====" >> "$logf"
    rm -f "$pidf"
    if use_tmux; then
        tmux kill-session -t "$name" 2>/dev/null
        tmux new-session -d -s "$name" "bash -c $(printf '%q' "$line")"
    else
        nohup bash -c "$line" >/dev/null 2>&1 &
    fi
    for _ in 1 2 3 4 5 6 7 8 9 10; do [ -s "$pidf" ] && break; sleep 1; done
}
alive() { local p; p="$(cat "$1" 2>/dev/null)"; [ -n "$p" ] && kill -0 "$p" 2>/dev/null; }
last_exit() { grep -o '^\[exit [0-9]*\]' "$1" 2>/dev/null | tail -1 | tr -dc '0-9'; }
# clean stop: STOP file (train.py / exploit.py check it every update) + SIGINT where pkill exists
soft_stop() {  # RUNDIR PATTERN
    touch "$1/STOP"
    have pkill && pkill -INT -f "$2" 2>/dev/null
}
hard_kill() {  # PIDFILE PATTERN
    have pkill && pkill -KILL -f "$2" 2>/dev/null
    local p; p="$(cat "$1" 2>/dev/null)"; [ -n "$p" ] && kill -9 "$p" 2>/dev/null
}
# run_until DEADLINE LOGFILE cmd... : foreground step with a hard deadline (SIGINT, 60 s, then SIGKILL)
run_until() {
    local dl="$1" logf="$2"; shift 2
    local left=$(( dl - $(now) ))
    [ "$left" -gt 5 ] || { log "  no time left for: $*"; return 124; }
    echo "==== $(date) : $* (timeout ${left}s)" >> "$logf"
    timeout -s INT -k 60 "$left" "$@" >> "$logf" 2>&1
    local rc=$?
    echo "==== exit $rc $(date)" >> "$logf"
    return $rc
}

# ------------------------------------------------------------------ instance stop
stop_instance() {
    sync
    if [ -n "${NO_STOP:-}" ] || [ -z "${CONTAINER_ID:-}" ] || [ -z "${CONTAINER_API_KEY:-}" ]; then
        log "MOCK instance stop (CONTAINER_ID / CONTAINER_API_KEY unset or NO_STOP=1): would run 'vastai stop instance ${CONTAINER_ID:-<unset>}'"
        return 0
    fi
    have vastai || "$PYTHON" -m pip install -q vastai >/dev/null 2>&1 || "$PYTHON" -m pip install -q --break-system-packages vastai >/dev/null 2>&1
    log "stopping instance $CONTAINER_ID (vastai stop instance; the disk and every file survive)"
    vastai stop instance "$CONTAINER_ID" --api-key "$CONTAINER_API_KEY" >> "$LOG" 2>&1 \
        || "$PYTHON" -m vastai stop instance "$CONTAINER_ID" --api-key "$CONTAINER_API_KEY" >> "$LOG" 2>&1 \
        || log "ERROR: vastai stop failed; the autostop.sh backstop will retry"
}

# ------------------------------------------------------------------ phase A: training
exp_pidf() { echo "$LOGDIR/day_x_$(cfg_name "$1").pid"; }
rot_log() { echo "[$(ts)] $*" >> "$ROTLOG"; log "  [rotation] $*"; }
trainer_sps() {  # mean sps of the trainer's last N (default 5) train.csv rows, or "-"
    local f="$RUNS/$NAME/train.csv"
    [ -f "$f" ] || { echo "-"; return; }
    awk -F, -v n="${1:-5}" 'NR == 1 { for (i = 1; i <= NF; i++) if ($i == "sps") c = i; next }
        c { v[NR] = $c; last = NR } END { s = 0; k = 0; for (r = last; r > last - n && r > 1; r--) { s += v[r]; k++ }
        if (k) printf "%.0f", s / k; else print "-" }' "$f"
}
trainer_update() { tail -n 1 "$RUNS/$NAME/train.csv" 2>/dev/null | cut -d, -f2; }
gpu_free_mb() { have nvidia-smi && nvidia-smi --query-gpu=memory.free --format=csv,noheader,nounits 2>/dev/null | head -1 | tr -dc '0-9'; }
gpu_used() { have nvidia-smi && nvidia-smi --query-gpu=memory.used,memory.total,utilization.gpu --format=csv,noheader 2>/dev/null | head -1; }
distill_wanted() {  # DISTILL != 0, the worker exists, and the decks file lists at least one deck
    [ "$DISTILL" != 0 ] && [ -f "$DISTILL_WORKER" ] && [ -f "$DISTILL_DECKS" ] && "$PYTHON" -I -c \
        "import json, sys; sys.exit(0 if json.load(open(sys.argv[1], encoding='utf-8')).get('decks') else 1)" "$DISTILL_DECKS" 2>/dev/null
}
start_trainer() {
    mkdir -p "$RUNS/$NAME"
    local dset=""
    if [ "$(st_get DISTILL_ON)" = 1 ]; then
        if grep -q '^distill:' "$CFG"; then dset="distill.dir=$REPO/$DISTILL_DIR"
        else log "  WARN $CFG has no distill: block: the trainer does not read $DISTILL_DIR"; fi
    fi
    local sets="$TRAIN_SET $dset"
    # shellcheck disable=SC2046,SC2086
    RAYON_NUM_THREADS="$TRAIN_CORES" launch ptcg "$RUNS/$NAME/stdout.log" "$LOGDIR/day_trainer.pid" \
        "$PYTHON" -I py/python/train/train.py --config "$CFG" $( [ -n "${sets// /}" ] && echo --set $sets )
}
exp_graph_set() {  # extra --set for an exploiter: CUDA graphs only when the GPU has room (EXP_GRAPHS=auto)
    case "$EXP_GRAPHS" in
    0|false|off) echo "ppo.cuda_graphs=false ppo.buffer=host" ;;
    1|true|on) echo "" ;;
    *)  local free; free="$(gpu_free_mb)"
        if [ -n "$free" ] && [ "$free" -lt "$EXP_GRAPHS_MIN_FREE_MB" ]; then echo "ppo.cuda_graphs=false ppo.buffer=host"; else echo ""; fi ;;
    esac
}
start_exp() {  # CFG [extra --set words]
    local c="$1" n; n="$(cfg_name "$c")"; shift
    local extra="$*"
    mkdir -p "$RUNS/$n"
    rm -f "$RUNS/$n/STOP"
    local sets="$EXP_SET $extra"
    # shellcheck disable=SC2046,SC2086
    RAYON_NUM_THREADS="$EXP_CORES" launch "x_$n" "$RUNS/$n/stdout.log" "$(exp_pidf "$c")" \
        "$PYTHON" -I py/python/train/exploit.py --config "$c" $( [ -n "${sets// /}" ] && echo --set $sets )
}
stop_exp() {  # CFG WAIT_S: clean stop of one exploiter (STOP file + SIGINT), killed after WAIT_S
    local c="$1" w="$2" n; n="$(cfg_name "$c")"
    soft_stop "$RUNS/$n" "exploit.py --config $c"
    local t_end=$(( $(now) + w ))
    while alive "$(exp_pidf "$c")" && [ "$(now)" -lt "$t_end" ]; do sleep 3; done
    if alive "$(exp_pidf "$c")"; then log "  WARN exploiter $n still running ${w}s after STOP: killed"; hard_kill "$(exp_pidf "$c")" "exploit.py --config $c"; fi
    use_tmux && tmux kill-session -t "x_$n" 2>/dev/null
    rm -f "$RUNS/$n/STOP"
}
start_distill() {
    mkdir -p "$DISTILL_DIR"
    rm -f "$DISTILL_DIR/STOP"
    local args="${DISTILL_ARGS//@CKPT@/$RUNS/$NAME/latest.pt}"
    args="${args//@OUT@/$DISTILL_DIR}"
    # shellcheck disable=SC2086
    RAYON_NUM_THREADS="$DISTILL_CORES" launch distill "$DISTILL_DIR/stdout.log" "$LOGDIR/day_distill.pid" \
        "$PYTHON" -I "$DISTILL_WORKER" --decks "$DISTILL_DECKS" --gpu-duty "$DISTILL_DUTY" $args
}
seed_exploiters() {  # an empty league exploiter dir starts with the newest EXP_SEED_N snapshots of EXP_SEED_FROM
    ls "$EXP_DIR"/*.pt >/dev/null 2>&1 && return 0
    ls "$EXP_SEED_FROM"/*.pt >/dev/null 2>&1 || return 0
    mkdir -p "$EXP_DIR"
    local f
    for f in $(ls -t "$EXP_SEED_FROM"/*.pt | head -n "$EXP_SEED_N"); do cp -n "$f" "$EXP_DIR/"; done
    log "  seeded $EXP_DIR with $(ls "$EXP_DIR"/*.pt | wc -l | tr -d ' ') exploiter snapshots from $EXP_SEED_FROM"
}
n_snaps() { ls "$EXP_DIR"/${1:-}*.pt 2>/dev/null | wc -l | tr -d ' '; }
stop_training() {  # DEADLINE: clean stop of trainer + exploiters + distill worker, kill whatever is left at DEADLINE
    local dl="$1" c n
    log "  clean stop: trainer + exploiters + distill worker (STOP files + SIGINT), up to $(hms $(( dl - $(now) )))"
    soft_stop "$RUNS/$NAME" "train/train.py --config $CFG"
    for c in $EXP_CFGS; do n="$(cfg_name "$c")"; alive "$(exp_pidf "$c")" && soft_stop "$RUNS/$n" "exploit.py --config $c"; done
    alive "$LOGDIR/day_distill.pid" && soft_stop "$DISTILL_DIR" "$(basename "$DISTILL_WORKER")"
    while [ "$(now)" -lt "$dl" ]; do
        local any=""
        alive "$LOGDIR/day_trainer.pid" && any=1
        alive "$LOGDIR/day_distill.pid" && any=1
        for c in $EXP_CFGS; do alive "$(exp_pidf "$c")" && any=1; done
        [ -z "$any" ] && break
        sleep 5
    done
    alive "$LOGDIR/day_trainer.pid" && { log "  WARN trainer still running at the deadline: killed (last periodic latest.pt kept)"; hard_kill "$LOGDIR/day_trainer.pid" "train/train.py --config $CFG"; }
    alive "$LOGDIR/day_distill.pid" && { log "  WARN distill worker still running at the deadline: killed"; hard_kill "$LOGDIR/day_distill.pid" "$(basename "$DISTILL_WORKER")"; }
    for c in $EXP_CFGS; do
        alive "$(exp_pidf "$c")" && { log "  WARN exploiter $(cfg_name "$c") still running: killed"; hard_kill "$(exp_pidf "$c")" "exploit.py --config $c"; }
    done
    use_tmux && for s in ptcg distill $(tmux ls -F '#S' 2>/dev/null | grep '^x_' || true); do tmux kill-session -t "$s" 2>/dev/null; done
    rm -f "$RUNS/$NAME/STOP" "$DISTILL_DIR/STOP"; for c in $EXP_CFGS; do rm -f "$RUNS/$(cfg_name "$c")/STOP"; done
    grep -h '^saved ' "$RUNS/$NAME/stdout.log" 2>/dev/null | tail -1 | sed 's/^/  trainer: /' | tee -a "$LOG"
}
phase_a() {
    local A_END; A_END="$(st_get A_END)"
    local stop_at=$(( A_END - STOP_GRACE_MIN * 60 ))
    log "===== PHASE A START: training $CFG until $(date -d "@$stop_at" '+%H:%M' 2>/dev/null || echo "$stop_at") (+${STOP_GRACE_MIN} min clean stop), $(hms $(( A_END - $(now) ))) ====="
    mkdir -p "$RUNS/$NAME"
    local RESUME_FROM="${RESUME_FROM:-$RUNS/vast_next/latest.pt}"
    if [ ! -f "$RUNS/$NAME/latest.pt" ] && [ -f "$RESUME_FROM" ]; then
        cp -n "$RESUME_FROM" "$RUNS/$NAME/latest.pt" && log "  copied $RESUME_FROM -> $RUNS/$NAME/latest.pt (resume)"
    fi
    [ -f "$RUNS/$NAME/latest.pt" ] || log "  WARN no $RUNS/$NAME/latest.pt and no $RESUME_FROM: fresh run (BC warm start first)"
    ls -d decks/real/jp* >/dev/null 2>&1 || log "  WARN no decks/real/jp* lists: ship them with PACK_DATA=1 or run tools/build_pool.py"
    [ -n "$(st_get A_START_UPDATE)" ] || st_set A_START_UPDATE "$(ckpt_update "$RUNS/$NAME/latest.pt")"
    if [ -z "$(st_get DISTILL_ON)" ]; then  # decided once per day (a restarted day.sh keeps the trainer's args)
        if distill_wanted; then st_set DISTILL_ON 1; st_set DISTILL_DIR "$DISTILL_DIR"
        else
            st_set DISTILL_ON 0
            local why="no deck flagged in $DISTILL_DECKS"
            [ -f "$DISTILL_DECKS" ] || why="no $DISTILL_DECKS"
            [ -f "$DISTILL_WORKER" ] || why="no $DISTILL_WORKER"
            [ "$DISTILL" = 0 ] && why="DISTILL=0"
            log "  distill worker off ($why)"
        fi
    fi
    [ -z "${NO_EXPLOITERS:-}" ] && seed_exploiters
    rm -f "$RUNS/$NAME/STOP"
    local tries=0 dtries=0 c n
    alive "$LOGDIR/day_trainer.pid" || start_trainer
    log "  trainer started (log $RUNS/$NAME/stdout.log, $TRAIN_CORES env threads)"
    if [ "$(st_get DISTILL_ON)" = 1 ]; then
        for _ in $(seq 1 60); do [ -f "$RUNS/$NAME/latest.pt" ] && break; sleep 10; done
        alive "$LOGDIR/day_distill.pid" || start_distill
        log "  distill worker started: $DISTILL_WORKER --decks $DISTILL_DECKS --gpu-duty $DISTILL_DUTY -> $DISTILL_DIR ($DISTILL_CORES threads, log $DISTILL_DIR/stdout.log)"
    fi
    # exploiter rotation: one process at a time, EXP_ROTATION_MIN each, in EXP_CFGS order (resumes the day's index)
    local -a rot
    read -ra rot <<< "$EXP_CFGS"
    local nrot=${#rot[@]} ri cur="" slot_end=0 slot_t0=0 slot_tries=0
    ri="$(st_get ROT_IDX)"; ri="${ri:-0}"
    local first_at=$(( $(now) + EXP_START_DELAY ))
    [ -n "${NO_EXPLOITERS:-}" ] && nrot=0
    for c in "${rot[@]}"; do  # a restarted day.sh adopts an exploiter that is still running (never two at once)
        alive "$(exp_pidf "$c")" || continue
        if [ -z "$cur" ]; then cur="$c"; slot_t0="$(now)"; slot_end=$(( slot_t0 + EXP_ROTATION_MIN * 60 )); first_at=0
            rot_log "adopted the running exploiter $(cfg_name "$c") (new slot)"
        else stop_exp "$c" "$EXP_STOP_WAIT"; fi
    done
    [ "$nrot" -gt 0 ] && rot_log "phase A: ${nrot} exploiters rotating every ${EXP_ROTATION_MIN} min from $(date -d "@$first_at" '+%H:%M' 2>/dev/null || echo "$first_at"); trainer alone first"
    while [ "$(now)" -lt "$stop_at" ]; do
        sleep "$POLL"
        if ! alive "$LOGDIR/day_trainer.pid"; then
            local rc; rc="$(last_exit "$RUNS/$NAME/stdout.log")"
            if [ "$rc" = 0 ]; then
                log "  trainer exited 0 (ppo_updates reached?): phase A ends early"; break
            fi
            tries=$((tries + 1))
            if [ "$tries" -gt "$MAX_TRIES" ]; then log "  ERROR trainer died $tries times (last exit ${rc:-?}): phase A ends early"; break; fi
            log "  ERROR trainer not running (exit ${rc:-?}): restart $tries/$MAX_TRIES (resumes latest.pt)"
            tail -n 5 "$RUNS/$NAME/stdout.log" >> "$LOG"
            start_trainer
        fi
        if [ "$(st_get DISTILL_ON)" = 1 ] && ! alive "$LOGDIR/day_distill.pid"; then
            dtries=$((dtries + 1))
            if [ "$dtries" -le "$MAX_TRIES" ]; then
                log "  ERROR distill worker not running (exit $(last_exit "$DISTILL_DIR/stdout.log")): restart $dtries/$MAX_TRIES"
                tail -n 3 "$DISTILL_DIR/stdout.log" >> "$LOG"; start_distill
            elif [ "$dtries" -eq $((MAX_TRIES + 1)) ]; then
                log "  ERROR distill worker died $MAX_TRIES+ times: left off"
            fi
        fi
        [ "$nrot" -gt 0 ] && [ "$(now)" -ge "$first_at" ] || continue
        if [ -n "$cur" ]; then
            n="$(cfg_name "$cur")"
            if [ "$(now)" -ge "$slot_end" ] && [ $(( stop_at - $(now) )) -gt "$EXP_STOP_WAIT" ]; then  # else stop_training stops it
                stop_exp "$cur" "$EXP_STOP_WAIT"
                rot_log "stop $n after $(hms $(( $(now) - slot_t0 ))) ($(grep -c '^\[g' "$RUNS/$n/stdout.log" 2>/dev/null) updates logged in total, snapshots $n: $(n_snaps "${n}_"), league dir: $(n_snaps)); trainer sps $(trainer_sps) u$(trainer_update)"
                cur=""; ri=$((ri + 1)); st_set ROT_IDX "$ri"
            elif ! alive "$(exp_pidf "$cur")"; then
                slot_tries=$((slot_tries + 1))
                if [ "$slot_tries" -le "$MAX_TRIES" ]; then
                    log "  ERROR exploiter $n not running (exit $(last_exit "$RUNS/$n/stdout.log")): restart $slot_tries/$MAX_TRIES"
                    tail -n 3 "$RUNS/$n/stdout.log" >> "$LOG"; start_exp "$cur" $(exp_graph_set)
                else
                    rot_log "ERROR $n died $MAX_TRIES+ times in its slot: next exploiter"
                    cur=""; ri=$((ri + 1)); st_set ROT_IDX "$ri"
                fi
            fi
        fi
        if [ -z "$cur" ] && [ $(( stop_at - $(now) )) -ge $(( EXP_ROTATION_MIN * 60 / 4 > 600 ? 600 : EXP_ROTATION_MIN * 60 / 4 )) ]; then
            cur="${rot[$(( ri % nrot ))]}"; n="$(cfg_name "$cur")"
            local free gs; free="$(gpu_free_mb)"; gs="$(exp_graph_set)"
            local sps0; sps0="$(trainer_sps)"
            start_exp "$cur" $gs
            slot_t0="$(now)"; slot_end=$(( slot_t0 + EXP_ROTATION_MIN * 60 )); slot_tries=0
            rot_log "start $n (slot $((ri + 1)), until $(date -d "@$slot_end" '+%H:%M' 2>/dev/null || echo "$slot_end"), CUDA graphs $([ -n "$gs" ] && echo off || echo on), GPU free ${free:-?} MB); trainer sps before $sps0 u$(trainer_update)"
        fi
        # trainer starvation watch: sps with the current children (logged every ~10 polls)
        if [ $(( $(now) / POLL % 10 )) -eq 0 ]; then
            echo "[$(ts)] sps trainer $(trainer_sps) u$(trainer_update) exploiter ${cur:+$(cfg_name "$cur")} distill $(alive "$LOGDIR/day_distill.pid" && echo up || echo down) gpu $(gpu_used)" >> "$ROTLOG"
        fi
    done
    if [ -n "$cur" ]; then rot_log "phase A end: stopping $(cfg_name "$cur") with the others; trainer sps $(trainer_sps)"; fi
    stop_training "$A_END"
    log "  last eval: $(tail -n 3 "$RUNS/$NAME/eval.csv" 2>/dev/null | cut -d, -f1,3,6,7 | tr '\n' ' ')"
    st_set A_DONE "$(now)"
    log "===== PHASE A END ====="
}

ckpt_update() {  # PATH -> update number (or 0)
    [ -f "$1" ] || { echo 0; return; }
    "$PYTHON" -I -c "import site, sys; sys.path.append(site.getusersitepackages()); import torch; ck = torch.load(sys.argv[1], map_location='cpu', weights_only=False); print(int(ck.get('update', ck.get('state', {}).get('update', 0))))" "$1" 2>/dev/null || echo 0
}

# ------------------------------------------------------------------ phase B: meta check
phase_b() {
    local B_END; B_END="$(st_get B_END)"
    log "===== PHASE B START: meta check, $(hms $(( B_END - $(now) ))) ====="
    local snap="$RUNS/$NAME/day_snapshot.pt"
    if [ -z "$(st_get TAG)" ]; then
        [ -f "$RUNS/$NAME/latest.pt" ] || { log "  ERROR no $RUNS/$NAME/latest.pt: skipping phase B"; st_set B_VERDICT NONE; st_set B_DONE "$(now)"; return; }
        cp -f "$RUNS/$NAME/latest.pt" "$snap.tmp" && mv -f "$snap.tmp" "$snap"
        local upd; upd="$(ckpt_update "$snap")"
        st_set TAG "${NAME}_u${upd}"
        st_set SNAP "$snap"
    fi
    local TAG; TAG="$(st_get TAG)"; snap="$(st_get SNAP)"
    if [ "$META_CHECK" != 1 ]; then
        log "  META_CHECK=0: meta check skipped (checkpoint $snap frozen as $TAG for the builder)"
        st_set B_VERDICT SKIPPED; st_set B_DONE "$(now)"; return
    fi
    local out="decks/meta_check/$TAG" blog="$LOGDIR/day_B.log"
    mkdir -p "$out"
    log "  checkpoint $snap (frozen copy), tag $TAG, out $out, log $blog"
    local t0; t0="$(now)"; local span=$(( B_END - t0 ))
    # net 50% / search 35% / report + verdict the rest (bootstrap ~1-3 min)
    local net_end=$(( t0 + span * 50 / 100 )) s_end=$(( t0 + span * 85 / 100 ))
    local k=0 rc=1
    while [ $k -lt "$MAX_TRIES" ] && [ "$(now)" -lt $(( net_end - 30 )) ]; do
        k=$((k + 1))
        local mins; mins="$(awk "BEGIN{print ($net_end - $(now)) / 60 * 0.85}")"
        # shellcheck disable=SC2086
        run_until "$net_end" "$blog" "$PYTHON" -I py/python/deckbuild/meta_check.py play --out "$out" --ckpt "$snap" --tag net \
            --top "$MC_TOP" --lists "$MC_LISTS" --units "$MC_UNITS" --minutes "$mins" --envs "$MC_ENVS" --max-batch "$MC_ENVS" \
            --jp "$MC_JP" --jp-top "$MC_JP_TOP" --include $MC_S_INCLUDE --log-every 120
        rc=$?; [ $rc -eq 0 ] && break
        log "  ERROR net round robin exit $rc (try $k/$MAX_TRIES; resumes saved units)"; tail -n 5 "$blog" >> "$LOG"
    done
    log "  net round robin: $(grep -E '^unit [0-9]+/' "$blog" | tail -1)"
    k=0
    local pilot="${MC_S_PILOT//CKPT/$snap}"
    while [ $k -lt "$MAX_TRIES" ] && [ "$(now)" -lt $(( s_end - 30 )) ]; do
        k=$((k + 1))
        local mins; mins="$(awk "BEGIN{print ($s_end - $(now)) / 60 * 0.8}")"
        # shellcheck disable=SC2086
        run_until "$s_end" "$blog" "$PYTHON" -I py/python/deckbuild/meta_check.py play --out "$out" --ckpt "$snap" --tag search \
            --top "$MC_S_TOP" --lists "$MC_S_LISTS" --cross-only --include $MC_S_INCLUDE --units "$MC_S_UNITS" --minutes "$mins" \
            --envs "$MC_S_ENVS" --max-batch "$MC_S_ENVS" --pilot "$pilot" --procs "$SEARCH_PROCS" --log-every 120
        rc=$?; [ $rc -eq 0 ] && break
        log "  ERROR search round robin exit $rc (try $k/$MAX_TRIES)"; tail -n 5 "$blog" >> "$LOG"
    done
    log "  search round robin: $(grep -E '^unit [0-9]+/' "$blog" | tail -1)"
    local tags="net"; [ -f "$out/games_search.npz" ] && tags="net search"
    # shellcheck disable=SC2086
    run_until "$B_END" "$blog" "$PYTHON" -I py/python/deckbuild/meta_check.py report --out "$out" --tags $tags --boot "$MC_BOOT" \
        || { log "  ERROR report exit $?: retrying with 200 bootstrap samples"; run_until "$B_END" "$blog" "$PYTHON" -I py/python/deckbuild/meta_check.py report --out "$out" --tags $tags --boot 200; }
    local line
    line="$("$PYTHON" -I py/python/deckbuild/meta_check.py verdict --out "$out" 2>>"$blog" | grep '^META_CHECK' | tail -1)"
    if [ -n "$line" ]; then
        log "  $line"
        st_set B_VERDICT "$(echo "$line" | awk '{print $2}' | tr -d ':')"
    else
        log "  ERROR no verdict (see $blog): phase C treats it as FAIL"
        st_set B_VERDICT FAIL
    fi
    # pilot gap of the new checkpoint (report; the next day's pre-step uses it as the newest meta check)
    if [ -f "$out/games_net.npz" ]; then
        if run_until $(( $(now) + 600 )) "$blog" "$PYTHON" -I tools/pilot_gap.py --mc "$out" --quiet; then
            log "  $(grep '^PILOT_GAP' "$blog" | tail -1)"; st_set PILOT_B "$out/pilot_gap.json"
        else
            log "  ERROR tools/pilot_gap.py on $out failed (see $blog)"
        fi
    fi
    st_set B_DONE "$(now)"
    log "===== PHASE B END: $(st_get B_VERDICT) ($out/report.md) ====="
}

# ------------------------------------------------------------------ phase C: deck builder co-training
h2h_progress() {
    # progress metric that the saturated fixed bots can't give: the newest checkpoint vs the one the day resumed from
    [ -n "${NO_H2H:-}" ] && return 0
    local new="$RUNS/$NAME/latest.pt" base="${RESUME_FROM:-}"
    [ -f "$new" ] && [ -f "$base" ] || { log "  h2h: skipped (no $new or $base)"; return 0; }
    cp -f "$base" "$RUNS/$NAME/day_base.pt" 2>/dev/null
    # h2h.py skips pairs already in --out ("resumable"), and the labels are always base / new: a results file left by
    # an earlier day on the same box made day 5's h2h a no-op and its gate reuse day 4's result. Start a fresh file.
    [ -f "$LOGDIR/day_h2h.jsonl" ] && mv -f "$LOGDIR/day_h2h.jsonl" "$LOGDIR/day_h2h.$(date -u +%Y%m%d_%H%M%S).jsonl"
    log "===== H2H: $new vs the day's starting checkpoint (${H2H_GAMES:-1536} games) ====="
    timeout -s INT "${H2H_MAX_S:-5400}" "$PYTHON" -I evals/2026-11-11/h2h.py --players --extra "base=$RUNS/$NAME/day_base.pt" "new=$new" \
        --only-vs new --games "${H2H_GAMES:-1536}" --bot-games "${H2H_BOT_GAMES:-256}" --out "$LOGDIR/day_h2h.jsonl" \
        >> "$LOGDIR/day_h2h.log" 2>&1 && log "  h2h: $(tail -n 3 "$LOGDIR/day_h2h.log" | tr '\n' ' ')" || { log "  ERROR h2h failed (see $LOGDIR/day_h2h.log)"; return 0; }
    # Gate (GATE=1 default; day 3: u3754 beat u5047 53.6% [51.1, 56.1]): when the starting checkpoint beats the new one
    # (lower 95% Wilson bound of its win rate > 50%), phases B and C use the starting checkpoint; the new one is kept
    # as latest_rejected.pt. Ties / a better new checkpoint keep the new one.
    [ "${GATE:-1}" = 0 ] && return 0
    local g; g="$("$PYTHON" -I -c "
import json, math, sys
r = [json.loads(l) for l in open(sys.argv[1]) if l.strip()]
r = [x for x in r if {x.get('a'), x.get('b')} == {'base', 'new'}]
if not r: print('none'); sys.exit()
x = r[-1]; n = x['games']; w = x['win'] if x['a'] == 'base' else 1 - x['win']
z = 1.96; c = (w + z * z / (2 * n)) / (1 + z * z / n); h = z * math.sqrt(w * (1 - w) / n + z * z / (4 * n * n)) / (1 + z * z / n)
print(f'{\"reject\" if c - h > 0.5 else \"keep\"} base_wins={w:.3f} lo={c - h:.3f} n={n}')" "$LOGDIR/day_h2h.jsonl" 2>/dev/null)"
    st_set GATE "${g:-none}"
    case "$g" in
        reject*)
            mv -f "$new" "$RUNS/$NAME/latest_rejected.pt" && cp -f "$RUNS/$NAME/day_base.pt" "$new"
            log "  GATE: the starting checkpoint beats the new one ($g): phases B / C use the start; new kept as latest_rejected.pt" ;;
        keep*) log "  GATE: keep the new checkpoint ($g)" ;;
        *) log "  GATE: no base-vs-new result in $LOGDIR/day_h2h.jsonl: keep the new checkpoint" ;;
    esac
}

phase_c() {
    if [ -n "${NO_BUILD:-}" ]; then
        log "===== PHASE C: deck builder skipped (NO_BUILD=1) ====="
        st_set C_DONE "$(now)"; return 0
    fi
    local C_END; C_END="$(st_get C_END)"
    local TAG; TAG="$(st_get TAG)"; local snap; snap="$(st_get SNAP)"
    [ -n "$TAG" ] || { TAG="${NAME}_u$(ckpt_update "$RUNS/$NAME/latest.pt")"; st_set TAG "$TAG"; snap="$RUNS/$NAME/latest.pt"; st_set SNAP "$snap"; }
    local verdict; verdict="$(st_get B_VERDICT)"
    local out="decks/built/$TAG" clog="$LOGDIR/day_C.log"
    mkdir -p "$out"
    log "===== PHASE C START: deck builder co-training, $(hms $(( C_END - $(now) ))), meta check ${verdict:-NONE}, out $out, log $clog ====="
    local excl="[]"
    if [ "$verdict" != PASS ] && [ "$verdict" != SKIPPED ]; then
        local vj="decks/meta_check/$TAG/verdict.json"
        excl="$("$PYTHON" -I -c "import json, sys; v = json.load(open(sys.argv[1])); print(json.dumps(sorted(v.get('flagged', {}))).replace(' ', ''))" "$vj" 2>/dev/null)"
        [ -n "$excl" ] && [ "$excl" != "[]" ] || excl='["Crustle","Slowking","Rocket_s_Honchkrow"]'
        log "  meta check did not pass: $excl FLAGGED in the build reports (still in the field at their real online share; not excluded)"
    fi
    st_set C_EXCLUDE "$excl"
    local span=$(( C_END - $(now) ))
    # minutes: final build FINAL_FRAC of the box (search part = /(1+FINAL_OVH)), the rest split over the rounds:
    # build 40% (search part /(1+BUILD_OVH)), train 60%
    local plan; plan="$(awk -v s="$span" -v r="$COTRAIN_ROUNDS" -v ff="$FINAL_FRAC" -v bo="$BUILD_OVH" -v fo="$FINAL_OVH" -v tail="$(( COTRAIN_TAIL + STOP_GRACE_MIN * 60 ))" 'BEGIN{
        if (r < 1) { f = s / (1 + fo) / 60; print 0, 0, f; exit }
        f = s * ff / (1 + fo) / 60; rest = s * (1 - ff);
        b = rest / r * 0.4 / (1 + bo) / 60; t = (rest / r * 0.6 - tail) / 60; if (t < 1) t = 1; print b, t, f }')"
    local bmin tmin fmin; read -r bmin tmin fmin <<< "$plan"
    log "  plan: $COTRAIN_ROUNDS rounds x (build $bmin search min + train $tmin PPO min), final build $fmin search min + verification to the end; hard end $(date -d "@$C_END" '+%H:%M' 2>/dev/null || echo "$C_END")"
    local -a bset rset tset
    read -ra bset <<< "$BUILD_SET"; read -ra rset <<< "$COTRAIN_ROUND_SET"; read -ra tset <<< "$TRAIN_SET"
    local pilots='["CKPT"]'
    if [ -n "$VERIFY_PILOT2" ] && [ -f "$VERIFY_PILOT2" ]; then pilots="[\"CKPT\",\"$VERIFY_PILOT2\"]"
    elif [ -n "$VERIFY_PILOT2" ]; then log "  WARN second verification pilot $VERIFY_PILOT2 missing: verifying with the newest checkpoint only"; fi
    log "  verification pilots: $pilots (CKPT = the final build's checkpoint)"
    bset=("out=decks/built/$TAG/{name}" "cotrain.dir=decks/built/$TAG/cotrain" "name=$TAG" "flagged=$excl" "verify.pilots=$pilots" "verify.procs=$SEARCH_PROCS" "${bset[@]}")
    local k=0 rc=1 rounds="$COTRAIN_ROUNDS" start=0
    while [ $k -lt "$MAX_TRIES" ] && [ "$(now)" -lt $(( C_END - 60 )) ]; do
        k=$((k + 1))
        # shellcheck disable=SC2086
        run_until $(( C_END + 120 )) "$clog" "$PYTHON" -I py/python/deckbuild/cotrain.py --build-config "$BUILD_CFG" --train-config "$CFG" \
            --ckpt "$snap" --rounds "$rounds" --start-round "$start" --build-minutes "$bmin" --train-minutes "$tmin" --final-minutes "$fmin" \
            --deadline "$C_END" --build-set "${bset[@]}" --round-build-set "${rset[@]}" ${TRAIN_SET:+--train-set "${tset[@]}"} \
            --grace $(( STOP_GRACE_MIN * 60 )) --train-tail "$COTRAIN_TAIL" --build-overhead "$BUILD_OVH" --final-overhead "$FINAL_OVH"
        rc=$?
        [ -f "$out/${TAG}_final/report.md" ] && break
        log "  ERROR cotrain exit $rc without a final report (try $k/$MAX_TRIES): retrying the final build only"; tail -n 5 "$clog" >> "$LOG"
        rounds=0; start=0
    done
    if [ ! -f "$out/${TAG}_final/report.md" ] && [ -f "$out/${TAG}_final/state.pkl" ]; then
        log "  final build has no report: --final-only rescue with a small final evaluation"
        run_until $(( C_END + SAFETY_MIN * 60 / 2 )) "$clog" "$PYTHON" -I py/python/deckbuild/build.py --config "$BUILD_CFG" \
            --final-only --set "${bset[@]}" "name=${TAG}_final" "ckpt=$RUNS/$NAME/latest.pt" final.units=8 verify.top=0
    fi
    "$PYTHON" -I tools/vast/day_summary.py builtreport --tag "$TAG" --verdict "${verdict:-NONE}" --exclude "$excl" >> "$clog" 2>&1 \
        || log "  ERROR writing $out/report.md"
    [ -f "$out/report.md" ] && log "  wrote $out/report.md"
    st_set C_DONE "$(now)"
    log "===== PHASE C END ====="
}

# ------------------------------------------------------------------ main
plan_day() {
    local hours="$1"
    if [ -n "${FRESH_DAY:-}" ] || [ ! -f "$STATE" ] || [ -n "$(st_get DONE)" ]; then
        local t0 total; t0="$(now)"; total="$(awk "BEGIN{print int($hours * 3600)}")"
        local a_end=$(( t0 + $(awk "BEGIN{print int($total * $A_FRAC)}") ))
        local b_end=$(( a_end + $(awk "BEGIN{print int($total * $B_FRAC)}") ))
        local end=$(( t0 + total )) c_end=$(( t0 + total - SAFETY_MIN * 60 ))
        [ -f "$STATE" ] && mv -f "$STATE" "$STATE.$(date +%Y%m%d_%H%M%S)"
        { echo "T0=$t0"; echo "HOURS=$hours"; echo "A_END=$a_end"; echo "B_END=$b_end"; echo "C_END=$c_end"; echo "END=$end"; } > "$STATE"
        log "########## DAY START: $hours h, ends $(date -d "@$end" 2>/dev/null || echo "$end"); A $(hms $(( a_end - t0 ))), B $(hms $(( b_end - a_end ))), C $(hms $(( c_end - b_end ))), safety ${SAFETY_MIN} min ##########"
    else
        log "########## DAY RESUME: plan from $STATE (ends $(date -d "@$(st_get END)" 2>/dev/null || st_get END)) ##########"
    fi
}
refresh_meta() {  # pre-step: tools/refresh_meta.sh (fetch + build_pool + meta weights + pilot gap); NO_FETCH=1: pilot gap only
    # the pilot gap goes to decks/pilot_gap.json (the default DISTILL_DECKS); a hand-picked DISTILL_DECKS is never overwritten
    local pg="${PILOT_OUT:-decks/pilot_gap.json}"
    if [ -z "${NO_FETCH:-}" ]; then
        log "  pre-step: tools/refresh_meta.sh (online fields, decklists, build_pool, meta weights, pilot gap; <= ~1.5 h, log $LOGDIR/day_meta.log)"
        PILOT_OUT="$pg" REFRESH_LOG="$LOGDIR/day_meta.log" timeout -k 60 "${REFRESH_TIMEOUT:-5400}" bash tools/refresh_meta.sh > "$LOGDIR/day_meta.out" 2>&1 \
            || log "  WARN tools/refresh_meta.sh exit $? (steps that failed kept their old files)"
        sed -n '/^== refresh_meta summary/,$p' "$LOGDIR/day_meta.out" | sed 's/^/  /' | tee -a "$LOG"
    else
        log "  pre-step: NO_FETCH=1, no downloads; pilot gap from the newest meta check only"
        if find decks/meta_check -name games_net.npz 2>/dev/null | grep -q . || [ -n "${PILOT_MC:-}" ]; then
            timeout 900 "$PYTHON" -I tools/pilot_gap.py --quiet --out "$pg" ${PILOT_MC:+--mc "$PILOT_MC"} >> "$LOGDIR/day_meta.log" 2>&1 \
                && log "  $(grep '^PILOT_GAP' "$LOGDIR/day_meta.log" | tail -1)" || log "  WARN tools/pilot_gap.py failed (old $pg kept if any)"
        else
            log "  no meta check yet: no pilot gap"
        fi
    fi
    [ -f "$pg" ] && st_set PILOT_PRE "$pg"
    st_set META_DONE "$(now)"
}
arm_backstop() {
    [ -n "${NO_STOP:-}" ] || [ -z "${CONTAINER_ID:-}" ] || [ -z "${CONTAINER_API_KEY:-}" ] && { log "  backstop: none (no CONTAINER_ID / API key, or NO_STOP)"; return; }
    local old; old="$(st_get BACKSTOP_PID)"; [ -n "$old" ] && kill "$old" 2>/dev/null
    local h; h="$(awk "BEGIN{print ($(st_get END) + 600 - $(now)) / 3600}")"
    nohup bash tools/vast/autostop.sh "$h" > "$LOGDIR/autostop.log" 2>&1 &
    st_set BACKSTOP_PID $!
    log "  backstop: autostop.sh armed for $h h (pid $!), in case day.sh dies"
}

# The main block sits in { ...; exit; } so bash parses all of it before running: unpacking a new tarball (or editing
# this file) while a day is running cannot make the running bash read shifted lines afterwards.
{
cmd="${1:-status}"
case "$cmd" in
start)
    HOURS="${2:-23.5}"
    [ -f py/ptcg_py.abi3.so ] || [ -f py/ptcg_py.so ] || [ -f py/ptcg_py.pyd ] || { echo "bindings not built: bash tools/vast/setup.sh" >&2; exit 1; }
    if use_tmux; then
        tmux has-session -t day 2>/dev/null && { echo "tmux session 'day' exists: bash tools/vast/day.sh status / stop" >&2; exit 1; }
        tmux new-session -d -s day "bash $(printf '%q' "$REPO/tools/vast/day.sh") run $HOURS; bash"
        echo "day.sh running in tmux session 'day' (tmux attach -t day); log $LOG; status: bash tools/vast/day.sh status"
    else
        nohup bash "$REPO/tools/vast/day.sh" run "$HOURS" >> "$LOGDIR/day.nohup.log" 2>&1 &
        echo "day.sh running with nohup, pid $!; log $LOG"
    fi
    ;;
run)
    HOURS="${2:-23.5}"
    # shellcheck source=threads.sh
    source tools/vast/threads.sh >/dev/null
    TRAIN_CORES="${TRAIN_CORES:-$(( PTCG_CORES / 2 > 4 ? PTCG_CORES / 2 : 4 ))}"
    EXP_CORES="${EXP_CORES:-$(( PTCG_CORES / 4 > 2 ? PTCG_CORES / 4 : 2 ))}"       # one exploiter at a time now
    DISTILL_CORES="${DISTILL_CORES:-$(( PTCG_CORES / 4 > 2 ? PTCG_CORES / 4 : 2 ))}"
    plan_day "$HOURS"
    echo $$ > "$LOGDIR/day.pid"
    arm_backstop
    log "  cores $PTCG_CORES (trainer $TRAIN_CORES, exploiter $EXP_CORES, distill $DISTILL_CORES), python $PYTHON, git $(git rev-parse --short HEAD 2>/dev/null || cat REVISION 2>/dev/null || echo '?')"
    command -v nvidia-smi >/dev/null && nvidia-smi --query-gpu=name,memory.total --format=csv,noheader | sed 's/^/  gpu: /' | tee -a "$LOG"
    [ -n "$(st_get META_DONE)" ] || refresh_meta
    [ -n "$(st_get A_DONE)" ] || phase_a
    # h2h + gate right after training, so the meta check and the builder use the checkpoint the gate kept
    [ -n "$(st_get H2H_DONE)" ] || { h2h_progress; st_set H2H_DONE "$(now)"; }
    [ -n "$(st_get B_DONE)" ] || phase_b
    [ -n "$(st_get C_DONE)" ] || phase_c
    log "===== FINAL: summary ====="
    "$PYTHON" -I tools/vast/day_summary.py summary --state "$STATE" --log "$LOG" --out "$LOGDIR/day_summary.md" --run "$RUNS/$NAME" \
        --rotation "$ROTLOG" --distill-dir "$DISTILL_DIR" \
        >> "$LOG" 2>&1 && log "  wrote $LOGDIR/day_summary.md" || log "  ERROR day_summary.py failed"
    st_set DONE "$(now)"
    log "########## DAY DONE after $(hms $(( $(now) - $(st_get T0) ))) ##########"
    stop_instance
    ;;
status)
    exec bash tools/vast/day_status.sh
    ;;
stop)
    log "day.sh stop requested: clean stop of every child; the instance keeps running"
    p="$(cat "$LOGDIR/day.pid" 2>/dev/null)"; [ -n "$p" ] && kill "$p" 2>/dev/null
    use_tmux && tmux kill-session -t day 2>/dev/null
    have pkill && pkill -f "deckbuild/(cotrain|build|meta_check).py" 2>/dev/null
    b="$(st_get BACKSTOP_PID)"; [ -n "$b" ] && kill "$b" 2>/dev/null
    stop_training $(( $(now) + STOP_GRACE_MIN * 60 ))
    echo "stopped. The plan stays in $STATE: 'day.sh start' resumes it (FRESH_DAY=1 for a new day)."
    ;;
*)
    sed -n '2,7p' "$0"; exit 1 ;;
esac
exit $?
}
