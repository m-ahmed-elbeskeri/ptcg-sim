# Sourced by setup.sh / run.sh: thread counts from the cores this container may actually use.
# nproc follows the CPU affinity mask but not a cgroup CPU quota (docker --cpus), which vast boxes often
# have, so take the smaller of the two. Override with PTCG_CORES=N.
_ptcg_cores() {
    local n q p
    n="$(env -u OMP_NUM_THREADS -u OMP_THREAD_LIMIT nproc 2>/dev/null || echo 4)"  # GNU nproc obeys OMP_NUM_THREADS
    if [ -r /sys/fs/cgroup/cpu.max ]; then                      # cgroup v2: "quota period" or "max period"
        read -r q p < /sys/fs/cgroup/cpu.max
    elif [ -r /sys/fs/cgroup/cpu/cpu.cfs_quota_us ]; then       # cgroup v1
        q="$(cat /sys/fs/cgroup/cpu/cpu.cfs_quota_us)"; p="$(cat /sys/fs/cgroup/cpu/cpu.cfs_period_us)"
    fi
    if [ -n "${q:-}" ] && [ "$q" != "max" ] && [ "${q:-0}" -gt 0 ] 2>/dev/null; then
        q=$(( (q + p - 1) / p ))
        [ "$q" -lt "$n" ] && n="$q"
    fi
    echo "$n"
}
PTCG_CORES="${PTCG_CORES:-$(_ptcg_cores)}"
# Rust env pool: VecEnv(threads=0) == rayon default == RAYON_NUM_THREADS, i.e. every usable core.
export RAYON_NUM_THREADS="${RAYON_NUM_THREADS:-$PTCG_CORES}"
# torch / numpy intra-op threads: the trainer's CPU work is small next to the env pool when a GPU is
# present, so keep them few (they would otherwise spin against the rayon workers); on CPU-only use half.
if command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >/dev/null 2>&1; then
    _t=$(( PTCG_CORES / 8 )); [ "$_t" -lt 2 ] && _t=2; [ "$_t" -gt 8 ] && _t=8
else
    _t=$(( PTCG_CORES / 2 )); [ "$_t" -lt 1 ] && _t=1
fi
export OMP_NUM_THREADS="${OMP_NUM_THREADS:-$_t}" MKL_NUM_THREADS="${MKL_NUM_THREADS:-$_t}"
unset _t
echo "cores: $PTCG_CORES usable (nproc $(env -u OMP_NUM_THREADS -u OMP_THREAD_LIMIT nproc 2>/dev/null)) -> RAYON_NUM_THREADS=$RAYON_NUM_THREADS OMP_NUM_THREADS=$OMP_NUM_THREADS"
