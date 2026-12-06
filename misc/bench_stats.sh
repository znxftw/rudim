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

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd))"
cd "$ROOT"

COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo nogit)"
LABEL="${LABEL:-$COMMIT}"
OUT="stats_${LABEL}_$(date +%Y%m%d_%H%M%S).txt"
BIN="./target/profiling/rudim"

cargo build --profile profiling --quiet

{
  echo "=== ${LABEL} (${COMMIT}) ==="
  echo "--- bench & perf (3 runs) ---"
  PERF_OUT="$(perf stat -r 3 \
    -e cycles,instructions,branches,branch-misses,L1-dcache-loads,L1-dcache-stores,cache-references,cache-misses,dTLB-load-misses \
    -- "$BIN" bench 2>&1)" || { echo "$PERF_OUT" >&2; exit 1; }
  echo "$PERF_OUT" | grep -E "nodes|cycles|instructions|branches|branch-misses|L1-dcache|cache-references|cache-misses|dTLB-load-misses|seconds time" || echo "$PERF_OUT"

  if [[ "$RUN_CG" -eq 1 ]]; then
    echo "--- cachegrind (deterministic) ---"
    CG_OUT="$(valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes \
      --cachegrind-out-file=/dev/null "$BIN" bench 2>&1)" || { echo "$CG_OUT" >&2; exit 1; }
    echo "$CG_OUT" | grep -E "I   refs:|D   refs:|D1  misses:|LLd misses:|Branches:|Mispredicts:" || echo "$CG_OUT"
  fi
} > "$OUT"

cat "$OUT"
