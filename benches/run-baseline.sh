#!/usr/bin/env bash
# Build both implementations and time the shared benchmark programs.
#
#   benches/run-baseline.sh
#
# Set TOL_LANG_DIR to point at the original checkout (default: ~/Github/tol-lang).
# Results are written to benches/tol-lang-baseline.txt.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OLD="${TOL_LANG_DIR:-$HOME/Github/tol-lang}"
OUT="$ROOT/benches/tol-lang-baseline.txt"

cargo build --release -p tol --manifest-path "$ROOT/Cargo.toml"
(cd "$OLD" && cargo build --release)

NEW_BIN="$ROOT/target/release/tol"
OLD_BIN="$OLD/target/release/tol-lang"

: > "$OUT"
echo "# Best of 3 wall-clock runs, in milliseconds" >> "$OUT"

for program in "$ROOT"/benches/programs/*.tol; do
    name="$(basename "$program" .tol)"
    for impl in old new; do
        if [ "$impl" = old ]; then
            bin="$OLD_BIN"
        else
            bin="$NEW_BIN"
        fi

        best=""
        for _ in 1 2 3; do
            start=$(date +%s%N)
            if [ "$impl" = old ]; then
                TOL_STDLIB="$OLD/stdlib" "$bin" takbo "$program" >/dev/null 2>&1 || {
                    best="skip"
                    break
                }
            else
                "$bin" takbo "$program" >/dev/null 2>&1 || {
                    best="skip"
                    break
                }
            fi
            end=$(date +%s%N)
            ms=$(( (end - start) / 1000000 ))
            if [ -z "$best" ] || [ "$ms" -lt "$best" ]; then
                best="$ms"
            fi
        done
        echo "$name $impl ${best}ms" >> "$OUT"
    done
done

cat "$OUT"
