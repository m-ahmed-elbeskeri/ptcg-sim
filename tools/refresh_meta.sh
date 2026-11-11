#!/usr/bin/env bash
# Refresh every meta input in one go (Linux / Git Bash), then rebuild what depends on it. Idempotent: the fetchers
# cache what they downloaded, a step that fails (no network, a site change) keeps the old files, and the next run
# simply tries again. Polite: the fetchers send one request per second with a generic User-Agent.
#
#     bash tools/refresh_meta.sh            # everything below; prints a summary
#     NO_LISTS=1 bash tools/refresh_meta.sh # online field + weights + pilot gap only (no list downloads / build_pool)
#
# Steps (each with its own timeout):
#   1. tools/fetch_limitless_online.py --limit $ONLINE_LIMIT  decks/limitless_online/meta.json (entry shares + real
#                                                             match WR); the old file is restored if the new one is
#                                                             missing / not JSON / has fewer than 5 archetypes
#   2. tools/fetch_online_lists.py                           online decklists per archetype -> decks/limitless/online-*
#   3. tools/fetch_limitless_jp.py --days $JP_DAYS --top $JP_TOP   Japanese City Leagues -> decks/limitless_jp/
#   4. tools/fetch_limitless.py --recent $RECENT             newest international events -> decks/limitless/<id>/
#      (2-4 need external/pokemon-tcg-data to map cards; without it they are skipped: run this script on the PC
#       before tools/vast/pack.sh PACK_DATA=1, the box then only refreshes the online field)
#   5. tools/build_pool.py   only when 2-4 added list files (or decks/real is missing); decks/real + data/real_cards.json
#                            are backed up first and restored if it fails
#   6. tools/meta_weights.py py/python/train/configs/meta_weights.json (meta-weighted deal); old file kept on failure
#   7. tools/pilot_gap.py    from the newest meta check (decks/meta_check/**/games_net.npz, or $PILOT_MC) ->
#                            $PILOT_OUT (default decks/pilot_gap.json + .md), skipped when there is no meta check
# Env: PYTHON, ONLINE_LIMIT (50), JP_DAYS (14), JP_TOP (4), RECENT (8), NO_LISTS, NO_PILOT_GAP, PILOT_MC, PILOT_OUT,
# REFRESH_LOG (default: stdout only).
set -uo pipefail
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO"
PYTHON="${PYTHON:-$(command -v python 2>/dev/null || command -v python3)}"
ONLINE_LIMIT="${ONLINE_LIMIT:-50}"; JP_DAYS="${JP_DAYS:-14}"; JP_TOP="${JP_TOP:-4}"; RECENT="${RECENT:-8}"
PILOT_OUT="${PILOT_OUT:-decks/pilot_gap.json}"
LOGF="${REFRESH_LOG:-}"
export PYTHONUTF8=1 PYTHONUNBUFFERED=1
declare -a SUMMARY=()
note() { echo "[refresh_meta $(date '+%H:%M:%S')] $*"; }
add() { SUMMARY+=("$*"); }
have() { command -v "$1" >/dev/null 2>&1; }
# step NAME TIMEOUT cmd... : runs with a timeout, output to the step log (and $LOGF), returns the exit code
step() {
    local name="$1" t="$2"; shift 2
    local out; out="$(mktemp)"
    note "$name: $*"
    if have timeout; then timeout -k 30 "$t" "$@" > "$out" 2>&1; else "$@" > "$out" 2>&1; fi
    local rc=$?
    [ -n "$LOGF" ] && { echo "==== $(date) $name (exit $rc): $*"; cat "$out"; } >> "$LOGF"
    tail -n 4 "$out" | sed 's/^/    /'
    LAST_OUT="$(cat "$out")"; rm -f "$out"
    return $rc
}
n_lists() { find decks/limitless decks/limitless_jp -name '[0-9]*.json' 2>/dev/null | wc -l | tr -d ' '; }
n_real() { find decks/real -name '*.txt' 2>/dev/null | wc -l | tr -d ' '; }
json_ok() {  # FILE MIN_ARCHETYPES
    "$PYTHON" -I -c "import json, sys; d = json.load(open(sys.argv[1], encoding='utf-8')); sys.exit(0 if len(d.get('archetypes', {})) >= int(sys.argv[2]) else 1)" "$1" "$2" 2>/dev/null
}

lists0="$(n_lists)"; real0="$(n_real)"

# 1. online fields
M=decks/limitless_online/meta.json
[ -f "$M" ] && cp -f "$M" "$M.bak"
if step online 900 "$PYTHON" -I tools/fetch_limitless_online.py --limit "$ONLINE_LIMIT" && json_ok "$M" 5; then
    add "online fields: $(echo "$LAST_OUT" | grep -E '^[0-9]+ events' | tail -1 || echo updated)"
    rm -f "$M.bak"
else
    if [ -f "$M.bak" ]; then mv -f "$M.bak" "$M"; fi
    add "online fields: FAILED, kept the previous $M"
fi

# 2-4. decklists (need the card database to map card codes)
if [ -n "${NO_LISTS:-}" ]; then
    add "decklists: skipped (NO_LISTS)"
elif [ ! -d external/pokemon-tcg-data ]; then
    add "decklists: skipped (no external/pokemon-tcg-data on this machine; refresh on the PC + pack.sh PACK_DATA=1)"
else
    step online-lists 1800 "$PYTHON" -I tools/fetch_online_lists.py && add "online lists: $(echo "$LAST_OUT" | grep -E '^saved ' | tail -1)" \
        || add "online lists: FAILED (kept old files)"
    step jp 1800 "$PYTHON" -I tools/fetch_limitless_jp.py --days "$JP_DAYS" --top "$JP_TOP" \
        && add "JP City Leagues: $(echo "$LAST_OUT" | grep -E 'City Leagues' | tail -1 | sed 's/;.*//')" || add "JP City Leagues: FAILED (kept old files)"
    step intl 1800 "$PYTHON" -I tools/fetch_limitless.py --recent "$RECENT" \
        && add "international: $(echo "$LAST_OUT" | grep -cE '^ *[0-9]+ .* lists, ') events listed" || add "international: FAILED (kept old files)"
fi
lists1="$(n_lists)"

# 5. pool + engine decks
if [ "$lists1" != "$lists0" ] || [ "$real0" = 0 ]; then
    rm -rf decks/.real.bak data/.real_cards.json.bak
    [ -d decks/real ] && cp -r decks/real decks/.real.bak
    [ -f data/real_cards.json ] && cp -f data/real_cards.json data/.real_cards.json.bak
    if step build_pool 1200 "$PYTHON" -I tools/build_pool.py && [ "$(n_real)" -gt 0 ]; then
        add "build_pool: decks/real $real0 -> $(n_real) lists ($lists0 -> $lists1 fetched lists)"
        rm -rf decks/.real.bak data/.real_cards.json.bak
    else
        if [ -d decks/.real.bak ]; then rm -rf decks/real; mv decks/.real.bak decks/real; fi
        [ -f data/.real_cards.json.bak ] && mv -f data/.real_cards.json.bak data/real_cards.json
        add "build_pool: FAILED, restored the previous decks/real ($real0 lists) + data/real_cards.json"
    fi
else
    add "build_pool: not needed (no new list files; decks/real has $real0 lists)"
fi

# 6. meta-weighted deal
W=py/python/train/configs/meta_weights.json
[ -f "$W" ] && cp -f "$W" "$W.bak"
if [ "$(n_real)" -gt 0 ] && step meta_weights 600 "$PYTHON" -I tools/meta_weights.py; then
    add "meta weights: $(echo "$LAST_OUT" | grep -E 'archetype patterns' | tail -1)"
    rm -f "$W.bak"
else
    [ -f "$W.bak" ] && mv -f "$W.bak" "$W"
    add "meta weights: FAILED or no decks/real, kept the previous $W"
fi

# 7. pilot gap from the newest meta check
if [ -n "${NO_PILOT_GAP:-}" ]; then
    add "pilot gap: skipped (NO_PILOT_GAP)"
elif [ -n "${PILOT_MC:-}" ] || find decks/meta_check -name games_net.npz 2>/dev/null | grep -q .; then
    if step pilot_gap 900 "$PYTHON" -I tools/pilot_gap.py --quiet --out "$PILOT_OUT" ${PILOT_MC:+--mc "$PILOT_MC"}; then
        add "pilot gap: $(echo "$LAST_OUT" | grep '^PILOT_GAP' | tail -1)"
    else
        add "pilot gap: FAILED (previous $PILOT_OUT kept if any)"
    fi
else
    add "pilot gap: no meta check yet (decks/meta_check/**/games_net.npz)"
fi

echo "== refresh_meta summary"
for s in "${SUMMARY[@]}"; do echo "   $s"; done
[ -n "$LOGF" ] && { echo "== refresh_meta summary $(date)"; for s in "${SUMMARY[@]}"; do echo "   $s"; done; } >> "$LOGF"
exit 0
