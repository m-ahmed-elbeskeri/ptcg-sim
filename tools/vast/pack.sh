#!/usr/bin/env bash
# Make a tarball of the repo for a box (simpler than cloning: packs HEAD plus, with PACK_DATA=1, the deck pool).
# The repo is on GitHub (m-ahmed-elbeskeri/ptcg-sim); cloning there works too.
# Contains every file of HEAD with LF line endings (git archive with autocrlf off, so the .sh scripts run
# on Linux), i.e. COMMIT FIRST: uncommitted edits are not included (a warning lists them).
# Since 2026-12 the generated deck pool (data/real_cards.json, decks/real/) is committed, so HEAD already holds it;
# PACK_DATA=1 only matters for uncommitted local changes to it.
# PACK_DATA=1 adds the local generated data anyway (then setup.sh skips build_pool unless inputs are newer).
#
#     bash tools/vast/pack.sh [out.tar.gz]      # default: ../ptcg-vast.tar.gz next to the repo
set -euo pipefail
REPO="$(git -C "$(dirname "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)"
cd "$REPO"
OUT="${1:-$(dirname "$REPO")/ptcg-vast.tar.gz}"
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    echo "WARNING: uncommitted changes are NOT in the tarball (it packs HEAD $(git rev-parse --short HEAD)):" >&2
    git status --short --untracked-files=no >&2
fi
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
git -c core.autocrlf=false -c core.eol=lf archive --format=tar --prefix=PokemonTCG/ -o "$tmp/repo.tar" HEAD
if [ -n "${PACK_DATA:-}" ] && [ -f data/real_cards.json ]; then
    # --force-local: a "C:" in a Git Bash path is not a remote host
    tar --force-local --transform 's,^,PokemonTCG/,' -rf "$tmp/repo.tar" data/real_cards.json data/coverage.json decks/real
fi
gzip -c "$tmp/repo.tar" > "$OUT"
echo "wrote $OUT ($(du -h "$OUT" | cut -f1), HEAD $(git rev-parse --short HEAD))"
echo "upload:  scp -P PORT \"$OUT\" root@HOST:/workspace/"
echo "unpack:  ssh -p PORT root@HOST 'cd /workspace && tar xzf ptcg-vast.tar.gz && bash PokemonTCG/tools/vast/setup.sh'"
