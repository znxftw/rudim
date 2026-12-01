#!/usr/bin/env bash
set -euo pipefail

RUN_CG=0
LABEL=""
for arg in "$@"; do
  if [[ "$arg" == "--cg" ]]; then
    RUN_CG=1
  else
    LABEL="$arg"
  fi
done

COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo nogit)"
LABEL="${LABEL:-$COMMIT}"
OUT="stats_${LABEL}_$(date +%Y%m%d_%H%M%S).txt"
BIN="./target/profiling/rudim"

cargo build --profile profiling --quiet

{
  echo "=== ${LABEL} (${COMMIT}) ==="
  echo "--- bench & perf (3 runs) ---"
  perf stat -r 3 \
    -e cycles,instructions,branches,branch-misses,L1-dcache-loads,L1-dcache-load-misses,LLC-loads,LLC-load-misses \
    -- "$BIN" bench 2>&1 \
    | grep -E "nodes|cycles|instructions|branches|branch-misses|L1-dcache|LLC-|seconds time" || true

  if [[ "$RUN_CG" -eq 1 ]]; then
    echo "--- cachegrind (deterministic) ---"
    valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes \
      --cachegrind-out-file=/dev/null "$BIN" bench 2>&1 \
      | grep -E "I   refs:|D   refs:|D1  misses:|LLd misses:|Branches:|Mispredicts:" || true
  fi
} > "$OUT"

cat "$OUT"
