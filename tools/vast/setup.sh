#!/usr/bin/env bash
# One-shot, idempotent set-up of a fresh Linux GPU box (vast.ai PyTorch image: Ubuntu + CUDA + conda/venv torch)
# for the ptcg trainer. Run from anywhere inside the repo (git clone or an unpacked tools/vast/pack.sh tarball):
#
#     bash tools/vast/setup.sh              # everything: deps, Rust, pool, bindings, self-tests, ~1.5 min smoke train
#     SKIP_TESTS=1 bash tools/vast/setup.sh # just build
#
# Env knobs:
#   PYTHON=/path/python   interpreter to use (default: the first of python / python3 that imports torch, else python3)
#   JOBS=N                cargo -j (default: usable cores)
#   TORCH_INDEX_URL=...   only if torch is missing: pip index for it (e.g. https://download.pytorch.org/whl/cpu)
#   SKIP_CARGO_TEST=1     skip `cargo test --release` of the engine crate (the slowest self-test)
#   SKIP_SMOKE=1          skip the smoke train
#   SMOKE_MIN=1           smoke-train PPO minutes (BC gets half of it)
#   FORCE_POOL=1          rebuild data/real_cards.json + decks/real even if present
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$REPO"
LOG_DIR="$REPO/tools/vast/logs"
mkdir -p "$LOG_DIR"
say() { printf '\n\033[1;36m== %s\033[0m\n' "$*"; }
die() { printf '\033[1;31mFAILED: %s\033[0m\n' "$*" >&2; exit 1; }

# shellcheck source=threads.sh
source "$REPO/tools/vast/threads.sh"
JOBS="${JOBS:-$PTCG_CORES}"
SUDO=""; [ "$(id -u)" -ne 0 ] && command -v sudo >/dev/null && SUDO="sudo"

# ---------------------------------------------------------------- system packages
say "system packages"
need=()
for p in gcc:build-essential make:build-essential pkg-config:pkg-config curl:curl git:git tmux:tmux rsync:rsync; do
    command -v "${p%%:*}" >/dev/null || need+=("${p#*:}")
done
if [ ${#need[@]} -gt 0 ]; then
    if command -v apt-get >/dev/null; then
        export DEBIAN_FRONTEND=noninteractive
        $SUDO apt-get update -qq
        # shellcheck disable=SC2046
        $SUDO apt-get install -y -qq --no-install-recommends ca-certificates $(printf '%s\n' "${need[@]}" | sort -u)
    else
        echo "missing ${need[*]} and no apt-get: install them yourself" >&2
    fi
fi

# ---------------------------------------------------------------- python
say "python"
if [ -z "${PYTHON:-}" ]; then
    # the vast image venv first: a non-interactive ssh has no venv on PATH, and /usr/bin/python3 has no torch
    for c in /venv/main/bin/python python python3; do
        if command -v "$c" >/dev/null && "$c" -c "import torch" 2>/dev/null; then PYTHON="$(command -v "$c")"; break; fi
    done
fi
if [ -z "${PYTHON:-}" ]; then
    command -v python3 >/dev/null || { $SUDO apt-get update -qq && $SUDO apt-get install -y -qq python3; }
    PYTHON="$(command -v python3)"
fi
if ! "$PYTHON" -m pip --version >/dev/null 2>&1; then
    $SUDO apt-get update -qq && $SUDO apt-get install -y -qq python3-pip
fi
echo "PYTHON=$PYTHON ($("$PYTHON" --version 2>&1))"
pipi() {  # pip install, tolerating PEP 668 "externally managed" system pythons
    "$PYTHON" -m pip install -q "$@" 2>/dev/null || "$PYTHON" -m pip install -q --break-system-packages "$@"
}
if ! "$PYTHON" -c "import torch" 2>/dev/null; then
    echo "torch missing: installing ${TORCH_INDEX_URL:+from $TORCH_INDEX_URL}"
    if [ -n "${TORCH_INDEX_URL:-}" ]; then pipi torch --index-url "$TORCH_INDEX_URL"; else pipi torch; fi
fi
pipi -r "$REPO/tools/vast/requirements.txt"
"$PYTHON" - <<'EOF'
import torch, numpy, yaml
print(f"torch {torch.__version__}  cuda {torch.version.cuda}  available {torch.cuda.is_available()}  numpy {numpy.__version__}")
if torch.cuda.is_available():
    for i in range(torch.cuda.device_count()):
        p = torch.cuda.get_device_properties(i)
        print(f"  gpu{i}: {p.name}  {p.total_memory / 2**30:.1f} GiB  sm_{p.major}{p.minor}  bf16 {torch.cuda.is_bf16_supported()}")
else:
    print("  no CUDA: the trainer falls back to CPU (slow; fine for the smoke test only)")
EOF

# ---------------------------------------------------------------- rust
say "rust toolchain"
[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"
if ! command -v cargo >/dev/null; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
    source "$HOME/.cargo/env"
fi
cargo --version

# ---------------------------------------------------------------- card pool + decks (generated, git-ignored)
say "card pool (tools/build_pool.py)"
if [ -n "${FORCE_POOL:-}" ] || [ ! -s data/real_cards.json ] || [ ! -d decks/real ] \
   || [ -n "$(find data/standard_cards.json data/effects decks/limitless tools/build_pool.py -newer data/real_cards.json -print -quit 2>/dev/null)" ]; then
    "$PYTHON" -I tools/build_pool.py > "$LOG_DIR/build_pool.log" 2>&1 || { tail -20 "$LOG_DIR/build_pool.log"; die "build_pool"; }
    head -4 "$LOG_DIR/build_pool.log"
else
    echo "data/real_cards.json up to date"
fi
echo "decks/real: $(find decks/real -name '*.txt' | wc -l) decks"

# ---------------------------------------------------------------- bindings (cdylib -> py/ptcg_py.abi3.so)
say "bindings (cargo build --release -j $JOBS)"
export PYO3_PYTHON="$PYTHON"
(cd py && cargo build --release -j "$JOBS" 2>&1 | tail -3)
so="py/target/release/libptcg_py.so"
[ -f "$so" ] || die "$so not built"
rm -f py/ptcg_py.so py/ptcg_py.cpython-*.so  # one extension only; Python would prefer the cpython-tagged one
cp -f "$so" py/ptcg_py.abi3.so
"$PYTHON" -I -c "import sys; sys.path.insert(0, 'py'); import ptcg_py; print('import ok:', ptcg_py.__file__, sorted(ptcg_py.layout())[:4], '...')"

[ -n "${SKIP_TESTS:-}" ] && { say "done (tests skipped)"; exit 0; }

# ---------------------------------------------------------------- self-tests
if [ -z "${SKIP_CARGO_TEST:-}" ]; then
    say "engine tests (cargo test --release -j $JOBS, no LTO)"
    # The release profile's fat LTO + 1 codegen unit costs ~25 min of link per test binary on a slow core;
    # tests only need opt-level 3, so override LTO / codegen units here (own target dir: the bindings'
    # fat-LTO artifacts in py/target are untouched).
    CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_TARGET_DIR="$REPO/target/test-nolto" \
        cargo test --release -j "$JOBS" > "$LOG_DIR/cargo_test.log" 2>&1 || { tail -40 "$LOG_DIR/cargo_test.log"; die "cargo test (log: $LOG_DIR/cargo_test.log)"; }
    grep -E "^test result:" "$LOG_DIR/cargo_test.log" | awk '{p+=$4; f+=$6} END {print "  passed " p ", failed " f}'
fi

say "random play + leak_check"
"$PYTHON" -I py/python/random_agent.py --games 3000 --envs 512 --leak-check | tee "$LOG_DIR/random_agent.log"
grep -q "leak_check: 0 " "$LOG_DIR/random_agent.log" || echo "WARNING: leak_check > 0 (rerun with PTCG_LEAK_DEBUG=1 for a report on stderr)"

say "bot-league leak_check (heuristic seat)"
"$PYTHON" -I py/python/random_agent.py --games 1000 --envs 256 --bot heuristic --leak-check | tee "$LOG_DIR/random_agent_bot.log"
grep -q "leak_check: 0 " "$LOG_DIR/random_agent_bot.log" || echo "WARNING: leak_check (bot) > 0"

say "training extras (py/tests/extras_check.py)"
"$PYTHON" -I py/tests/extras_check.py --module-dir py > "$LOG_DIR/extras_check.log" 2>&1 || { tail -30 "$LOG_DIR/extras_check.log"; die "extras_check"; }
tail -3 "$LOG_DIR/extras_check.log"

say "equivalence digests (py/tests/equiv_check.py --probe)"
# Records SHA-256 digests of every array in fixed-seed scenarios. If a reference made on another machine
# is present (tools/vast/equiv_ref.json, e.g. from the Windows build), compare against it.
"$PYTHON" -I py/tests/equiv_check.py --module-dir py --probe --out "$LOG_DIR/equiv_linux.json" > "$LOG_DIR/equiv_check.log" 2>&1 \
    || { tail -30 "$LOG_DIR/equiv_check.log"; die "equiv_check"; }
if [ -f tools/vast/equiv_ref.json ]; then
    "$PYTHON" -I py/tests/equiv_check.py --compare tools/vast/equiv_ref.json "$LOG_DIR/equiv_linux.json" | tail -12 \
        || echo "WARNING: digests differ from tools/vast/equiv_ref.json (different engine/pool commit, or a platform difference)"
fi

if [ -z "${SKIP_SMOKE:-}" ]; then
    m="${SMOKE_MIN:-1}"
    say "smoke train (~$m min PPO, run name vast_selftest)"
    sz=(env.n_envs=128)
    # CPU-only (e.g. a local Docker test): one 128 x 32 BC update takes >10 min on 2 cores, so shrink everything
    "$PYTHON" -c "import torch, sys; sys.exit(0 if torch.cuda.is_available() else 1)" \
        || sz=(env.n_envs=32 bc.rollout_len=8 ppo.rollout_len=8 bc.epochs=1 ppo.epochs=1 ppo.minibatch=128 model.layers=1 model.d=64 model.heads=2 model.ff=128)
    "$PYTHON" -I py/python/train/train.py --config py/python/train/configs/smoke.yaml --fresh --name vast_selftest \
        --set "${sz[@]}" bc.minutes="$(awk "BEGIN{print $m/2}")" ppo_minutes="$m" ppo_updates=50 \
              eval.every=1000 eval.games=32 eval.envs=16 'eval.opponents=["random"]' eval.at_start=false ckpt_every=5 \
        2>&1 | tee "$LOG_DIR/smoke_train.log"
    [ -f py/python/train/runs/vast_selftest/latest.pt ] || die "smoke train wrote no checkpoint"
fi
say "all good. Next: bash tools/vast/run.sh start py/python/train/configs/vast_4090.yaml"
