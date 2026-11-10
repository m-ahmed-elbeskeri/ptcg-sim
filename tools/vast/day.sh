#!/usr/bin/env bash
# One unattended day on a rented box: train -> meta check -> deck builder co-training -> summary -> STOP the instance.
#
#     bash tools/vast/day.sh start [TOTAL_HOURS]   # default 23.5; detached (tmux session "day", else nohup); returns
#     bash tools/vast/day.sh status                # one screen: phase, elapsed / remaining, eval, GPU, errors
#     bash tools/vast/day.sh stop                  # abort: clean-stop every child, NO instance stop (rm day.state to restart)
#     bash tools/vast/day.sh run [TOTAL_HOURS]     # foreground (what `start` runs)
#
# Wall-clock plan, fixed at the first start and kept in $LOGDIR/day.state (a restarted day.sh resumes the plan and
# skips finished phases; FRESH_DAY=1 discards it). First (NO_FETCH=1 skips): tools/fetch_limitless_online.py refreshes
# decks/limitless_online/meta.json (full online fields: entry shares + real match win rates) and tools/meta_weights.py
# rewrites the meta-weighted deal (configs/meta_weights.json); failures keep the shipped files.
# With T = TOTAL_HOURS from the start:
#   Phase A  [0, A_FRAC*T)            vast_next training: trainer + main / Crustle / pilot exploiters (start_next.sh
#                                     logic), resumed from runs/<name>/latest.pt or $RESUME_FROM. STOP_GRACE_MIN before
#                                     its end every child gets a clean stop (STOP file + SIGINT: finish the update, save
#                                     latest.pt), then is killed if still alive at the phase end.
#   Phase B  [A_end, A_end+B_FRAC*T)  meta_check.py on a frozen copy of the newest checkpoint: net round robin (16
#                                     international archetypes + the most-played JP Mega Kangaskhan ex archetypes),
#                                     ISMCTS on the top 6 + Crustle / Slowking / Honchkrow, report + verdict (real
#                                     match WR from the online fields when present, else top-8 share) ->
#                                     decks/meta_check/<tag>/report.md with a PASS/FAIL line against the pass bar.
#   Phase C  [B_end, T - SAFETY_MIN)  cotrain.py: COTRAIN_ROUNDS x (build with the newest ckpt, export, PPO with the
#                                     built decks) then a final build -> decks/built/<tag>/ (+ report.md). If B failed,
#                                     the flagged archetypes are excluded from the builder's seeds / meta field and the
#                                     report says the results may be biased.
#   Final    write $LOGDIR/day_summary.md, then stop the instance (vastai stop instance $CONTAINER_ID with
#            $CONTAINER_API_KEY -- never destroy). Without CONTAINER_ID (or NO_STOP=1) the stop is only logged.
#   Backstop with CONTAINER_ID set, autostop.sh is armed for T + 10 min, in case day.sh itself dies.
# Every phase step retries (resuming its own outputs) up to MAX_TRIES times while its deadline allows.
#
# Env knobs: LOGDIR (/workspace, else the repo), CFG, EXP_CFGS, RESUME_FROM (default runs/vast_4090/latest.pt), A_FRAC
# (0.58), B_FRAC (0.075), SAFETY_MIN (20), STOP_GRACE_MIN (10), MAX_TRIES (3), POLL (60 s), NO_EXPLOITERS=1, NO_STOP=1,
# TRAIN_CORES / EXP_CORES, TRAIN_SET / EXP_SET (extra --set overrides), MC_* / BUILD_* / COTRAIN_* (see below),
# SMOKE=1 (tiny sizes for a laptop test).
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
PYTHON="${PYTHON:-$(command -v python 2>/dev/null || command -v python3)}"
LOGDIR="${LOGDIR:-/workspace}"
[ -d "$LOGDIR" ] || LOGDIR="$REPO"
LOG="$LOGDIR/day.log"
STATE="$LOGDIR/day.state"
CFG="${CFG:-py/python/train/configs/vast_next.yaml}"
EXP_CFGS="${EXP_CFGS:-py/python/train/configs/exploit_next_main.yaml py/python/train/configs/exploit_next_crustle.yaml py/python/train/configs/exploit_next_pilot.yaml}"
RUNS=py/python/train/runs
A_FRAC="${A_FRAC:-0.58}"; B_FRAC="${B_FRAC:-0.075}"
SAFETY_MIN="${SAFETY_MIN:-20}"; STOP_GRACE_MIN="${STOP_GRACE_MIN:-10}"
MAX_TRIES="${MAX_TRIES:-3}"; POLL="${POLL:-60}"
# Phase B (meta check) sizes for a 5090 + 16-64 cores; each play step is also bounded by --minutes and a timeout
MC_TOP="${MC_TOP:-16}"; MC_LISTS="${MC_LISTS:-3}"; MC_UNITS="${MC_UNITS:-48}"; MC_ENVS="${MC_ENVS:-1024}"
MC_JP="${MC_JP:-*Mega_Kangaskhan*}"; MC_JP_TOP="${MC_JP_TOP:-4}"
MC_S_TOP="${MC_S_TOP:-6}"; MC_S_LISTS="${MC_S_LISTS:-2}"; MC_S_UNITS="${MC_S_UNITS:-64}"; MC_S_ENVS="${MC_S_ENVS:-256}"
MC_S_INCLUDE="${MC_S_INCLUDE:-Crustle Slowking Rocket_s_Honchkrow}"
MC_S_PILOT="${MC_S_PILOT:-search:CKPT,mode=is,sims=32,leaves=4,batch=1024}"
MC_BOOT="${MC_BOOT:-2000}"
# Phase C (deck builder): build config + overrides, rounds
BUILD_CFG="${BUILD_CFG:-py/python/deckbuild/configs/vast.json}"
BUILD_SET="${BUILD_SET:-}"
COTRAIN_ROUNDS="${COTRAIN_ROUNDS:-2}"
COTRAIN_ROUND_SET="${COTRAIN_ROUND_SET:-final.units=32 verify.top=0}"
COTRAIN_TAIL="${COTRAIN_TAIL:-420}"   # seconds a train round needs after its PPO minutes (final eval, behaviour, saves)
TRAIN_SET="${TRAIN_SET:-}"; EXP_SET="${EXP_SET:-}"
if [ -n "${SMOKE:-}" ]; then  # laptop smoke test: tiny everything (4 GB GPU / 8 GB RAM)
    POLL="${POLL_SMOKE:-5}"
    TRAIN_SET="${TRAIN_SET:-} env.n_envs=32 ppo.minibatch=256 ppo.cuda_graphs=false eval.every=4 eval.games=16 eval.envs=16 eval.behaviour.games=2 eval.behaviour.envs=2 ckpt_every=2 league.exploiters.refresh=2"
    EXP_SET="${EXP_SET:-} env.n_envs=16 ppo.minibatch=128 ppo.cuda_graphs=false ckpt_every=2 diag.games=0"
    MC_TOP=3; MC_LISTS=2; MC_UNITS=2; MC_ENVS=64; MC_JP_TOP=1
    MC_S_TOP=2; MC_S_LISTS=2; MC_S_UNITS=1; MC_S_ENVS=16; MC_S_INCLUDE="Crustle"
    MC_S_PILOT="search:CKPT,mode=is,sims=4,leaves=2,batch=64"; MC_BOOT=50
    BUILD_CFG=py/python/deckbuild/configs/smoke.json
    BUILD_SET="arena.n_envs=64 arena.max_batch=64 islands.human=1 islands.scratch=1 islands.init_pop=3 batch=2 batch_scratch=2 race.rounds=1 race.units=1 field.meta=3 field.elites=1 field.nash_units=1 field.rescore_units=1 final.top=2 final.units=2 verify.top=1 verify.units=1 verify.pilot=search:CKPT,mode=is,sims=4,leaves=2,batch=64 log_every=10"
    COTRAIN_ROUNDS=1; COTRAIN_ROUND_SET="final.units=1 verify.top=0"; COTRAIN_TAIL=60
fi
NAME="$(sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$CFG" | head -1)"
cfg_name() { sed -n 's/^name:[[:space:]]*\([^[:space:]#]*\).*/\1/p' "$1" | head -1; }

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
start_trainer() {
    mkdir -p "$RUNS/$NAME"
    # shellcheck disable=SC2086
    RAYON_NUM_THREADS="$TRAIN_CORES" launch ptcg "$RUNS/$NAME/stdout.log" "$LOGDIR/day_trainer.pid" \
        "$PYTHON" -I py/python/train/train.py --config "$CFG" ${TRAIN_SET:+--set $TRAIN_SET}
}
start_exp() {
    local c="$1" n; n="$(cfg_name "$c")"
    mkdir -p "$RUNS/$n"
    # shellcheck disable=SC2086
    RAYON_NUM_THREADS="$EXP_CORES" launch "x_$n" "$RUNS/$n/stdout.log" "$(exp_pidf "$c")" \
        "$PYTHON" -I py/python/train/exploit.py --config "$c" ${EXP_SET:+--set $EXP_SET}
}
stop_training() {  # DEADLINE: clean stop of trainer + exploiters, kill whatever is left at DEADLINE
    local dl="$1" c n
    log "  clean stop: trainer + exploiters (STOP files + SIGINT), up to $(hms $(( dl - $(now) )))"
    soft_stop "$RUNS/$NAME" "train/train.py --config $CFG"
    for c in $EXP_CFGS; do n="$(cfg_name "$c")"; soft_stop "$RUNS/$n" "exploit.py --config $c"; done
    while [ "$(now)" -lt "$dl" ]; do
        local any=""
        alive "$LOGDIR/day_trainer.pid" && any=1
        for c in $EXP_CFGS; do alive "$(exp_pidf "$c")" && any=1; done
        [ -z "$any" ] && break
        sleep 5
    done
    alive "$LOGDIR/day_trainer.pid" && { log "  WARN trainer still running at the deadline: killed (last periodic latest.pt kept)"; hard_kill "$LOGDIR/day_trainer.pid" "train/train.py --config $CFG"; }
    for c in $EXP_CFGS; do
        alive "$(exp_pidf "$c")" && { log "  WARN exploiter $(cfg_name "$c") still running: killed"; hard_kill "$(exp_pidf "$c")" "exploit.py --config $c"; }
    done
    use_tmux && for s in ptcg $(tmux ls -F '#S' 2>/dev/null | grep '^x_' || true); do tmux kill-session -t "$s" 2>/dev/null; done
    rm -f "$RUNS/$NAME/STOP"; for c in $EXP_CFGS; do rm -f "$RUNS/$(cfg_name "$c")/STOP"; done
    grep -h '^saved ' "$RUNS/$NAME/stdout.log" 2>/dev/null | tail -1 | sed 's/^/  trainer: /' | tee -a "$LOG"
}
phase_a() {
    local A_END; A_END="$(st_get A_END)"
    local stop_at=$(( A_END - STOP_GRACE_MIN * 60 ))
    log "===== PHASE A START: training $CFG until $(date -d "@$stop_at" '+%H:%M' 2>/dev/null || echo "$stop_at") (+${STOP_GRACE_MIN} min clean stop), $(hms $(( A_END - $(now) ))) ====="
    mkdir -p "$RUNS/$NAME"
    local RESUME_FROM="${RESUME_FROM:-$RUNS/vast_4090/latest.pt}"
    if [ ! -f "$RUNS/$NAME/latest.pt" ] && [ -f "$RESUME_FROM" ]; then
        cp -n "$RESUME_FROM" "$RUNS/$NAME/latest.pt" && log "  copied $RESUME_FROM -> $RUNS/$NAME/latest.pt (resume)"
    fi
    [ -f "$RUNS/$NAME/latest.pt" ] || log "  WARN no $RUNS/$NAME/latest.pt and no $RESUME_FROM: fresh run (BC warm start first)"
    ls -d decks/real/jp* >/dev/null 2>&1 || log "  WARN no decks/real/jp* lists: ship them with PACK_DATA=1 or run tools/build_pool.py"
    [ -n "$(st_get A_START_UPDATE)" ] || st_set A_START_UPDATE "$(ckpt_update "$RUNS/$NAME/latest.pt")"
    rm -f "$RUNS/$NAME/STOP"
    local tries=0 c n
    declare -A xt
    alive "$LOGDIR/day_trainer.pid" || start_trainer
    log "  trainer started (log $RUNS/$NAME/stdout.log, $TRAIN_CORES env threads)"
    if [ -z "${NO_EXPLOITERS:-}" ]; then
        for _ in $(seq 1 60); do [ -f "$RUNS/$NAME/latest.pt" ] && break; sleep 10; done  # fresh run: BC's first save
        for c in $EXP_CFGS; do rm -f "$RUNS/$(cfg_name "$c")/STOP"; alive "$(exp_pidf "$c")" || start_exp "$c"; log "  exploiter $(cfg_name "$c") started ($EXP_CORES env threads)"; done
    fi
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
        [ -n "${NO_EXPLOITERS:-}" ] && continue
        for c in $EXP_CFGS; do
            alive "$(exp_pidf "$c")" && continue
            n="$(cfg_name "$c")"; xt[$n]=$(( ${xt[$n]:-0} + 1 ))
            if [ "${xt[$n]}" -le "$MAX_TRIES" ]; then
                log "  ERROR exploiter $n not running: restart ${xt[$n]}/$MAX_TRIES"; tail -n 3 "$RUNS/$n/stdout.log" >> "$LOG"; start_exp "$c"
            elif [ "${xt[$n]}" -eq $((MAX_TRIES + 1)) ]; then
                log "  ERROR exploiter $n died $MAX_TRIES+ times: left off"
            fi
        done
    done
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
            --envs "$MC_S_ENVS" --max-batch "$MC_S_ENVS" --pilot "$pilot" --log-every 120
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
    st_set B_DONE "$(now)"
    log "===== PHASE B END: $(st_get B_VERDICT) ($out/report.md) ====="
}

# ------------------------------------------------------------------ phase C: deck builder co-training
phase_c() {
    local C_END; C_END="$(st_get C_END)"
    local TAG; TAG="$(st_get TAG)"; local snap; snap="$(st_get SNAP)"
    [ -n "$TAG" ] || { TAG="${NAME}_u$(ckpt_update "$RUNS/$NAME/latest.pt")"; st_set TAG "$TAG"; snap="$RUNS/$NAME/latest.pt"; st_set SNAP "$snap"; }
    local verdict; verdict="$(st_get B_VERDICT)"
    local out="decks/built/$TAG" clog="$LOGDIR/day_C.log"
    mkdir -p "$out"
    log "===== PHASE C START: deck builder co-training, $(hms $(( C_END - $(now) ))), meta check ${verdict:-NONE}, out $out, log $clog ====="
    local excl="[]"
    if [ "$verdict" != PASS ]; then
        local vj="decks/meta_check/$TAG/verdict.json"
        excl="$("$PYTHON" -I -c "import json, sys; v = json.load(open(sys.argv[1])); print(json.dumps(sorted(v.get('flagged', {}))).replace(' ', ''))" "$vj" 2>/dev/null)"
        [ -n "$excl" ] && [ "$excl" != "[]" ] || excl='["Crustle","Slowking","Rocket_s_Honchkrow"]'
        log "  meta check did not pass: excluding $excl from the builder's seeds / meta field; results flagged as possibly biased"
    fi
    st_set C_EXCLUDE "$excl"
    local span=$(( C_END - $(now) ))
    # minutes: final build 35% of the box (search part = /1.6), the rest split over the rounds: build 40% (/1.6), train 60%
    local plan; plan="$(awk -v s="$span" -v r="$COTRAIN_ROUNDS" -v tail="$(( COTRAIN_TAIL + STOP_GRACE_MIN * 60 ))" 'BEGIN{
        f = s * 0.35 / 1.6 / 60; rest = s * 0.65; if (r < 1) { f = s / 1.6 / 60; print 0, 0, f; exit }
        b = rest / r * 0.4 / 1.6 / 60; t = (rest / r * 0.6 - tail) / 60; if (t < 1) t = 1; print b, t, f }')"
    local bmin tmin fmin; read -r bmin tmin fmin <<< "$plan"
    log "  plan: $COTRAIN_ROUNDS rounds x (build $bmin search min + train $tmin PPO min), final build $fmin search min; hard end $(date -d "@$C_END" '+%H:%M' 2>/dev/null || echo "$C_END")"
    local -a bset rset tset
    read -ra bset <<< "$BUILD_SET"; read -ra rset <<< "$COTRAIN_ROUND_SET"; read -ra tset <<< "$TRAIN_SET"
    bset=("out=decks/built/$TAG/{name}" "cotrain.dir=decks/built/$TAG/cotrain" "name=$TAG" "exclude=$excl" "${bset[@]}")
    local k=0 rc=1 rounds="$COTRAIN_ROUNDS" start=0
    while [ $k -lt "$MAX_TRIES" ] && [ "$(now)" -lt $(( C_END - 60 )) ]; do
        k=$((k + 1))
        # shellcheck disable=SC2086
        run_until $(( C_END + 120 )) "$clog" "$PYTHON" -I py/python/deckbuild/cotrain.py --build-config "$BUILD_CFG" --train-config "$CFG" \
            --ckpt "$snap" --rounds "$rounds" --start-round "$start" --build-minutes "$bmin" --train-minutes "$tmin" --final-minutes "$fmin" \
            --deadline "$C_END" --build-set "${bset[@]}" --round-build-set "${rset[@]}" ${TRAIN_SET:+--train-set "${tset[@]}"} \
            --grace $(( STOP_GRACE_MIN * 60 )) --train-tail "$COTRAIN_TAIL"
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
refresh_meta() {  # before phase A: fresh Limitless online fields + meta-weighted deal (failures keep the shipped files)
    if [ -z "${NO_FETCH:-}" ]; then
        log "  fetching Limitless online fields (tools/fetch_limitless_online.py, <= 10 min)"
        if timeout 600 "$PYTHON" -I tools/fetch_limitless_online.py --limit "${ONLINE_LIMIT:-50}" >> "$LOGDIR/day_meta.log" 2>&1; then
            log "  $(grep -E '^[0-9]+ events' "$LOGDIR/day_meta.log" | tail -1)"
        else
            log "  WARN online fetch failed (no network?): keeping the shipped decks/limitless_online/meta.json"
        fi
        if timeout 300 "$PYTHON" -I tools/meta_weights.py >> "$LOGDIR/day_meta.log" 2>&1; then
            log "  meta-weighted deal refreshed: $(grep -E 'dealing slots' "$LOGDIR/day_meta.log" | tail -1)"
        else
            log "  WARN tools/meta_weights.py failed: keeping the shipped configs/meta_weights.json"
        fi
    fi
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
    EXP_CORES="${EXP_CORES:-$(( PTCG_CORES / 6 > 2 ? PTCG_CORES / 6 : 2 ))}"
    plan_day "$HOURS"
    echo $$ > "$LOGDIR/day.pid"
    arm_backstop
    log "  cores $PTCG_CORES (trainer $TRAIN_CORES, exploiters $EXP_CORES each), python $PYTHON, git $(git rev-parse --short HEAD 2>/dev/null || cat REVISION 2>/dev/null || echo '?')"
    command -v nvidia-smi >/dev/null && nvidia-smi --query-gpu=name,memory.total --format=csv,noheader | sed 's/^/  gpu: /' | tee -a "$LOG"
    [ -n "$(st_get META_DONE)" ] || refresh_meta
    [ -n "$(st_get A_DONE)" ] || phase_a
    [ -n "$(st_get B_DONE)" ] || phase_b
    [ -n "$(st_get C_DONE)" ] || phase_c
    log "===== FINAL: summary ====="
    "$PYTHON" -I tools/vast/day_summary.py summary --state "$STATE" --log "$LOG" --out "$LOGDIR/day_summary.md" --run "$RUNS/$NAME" \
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
