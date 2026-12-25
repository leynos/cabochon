#!/bin/sh
# Record the actual arguments and check solver selection before any tool runs.
set -eu
case "$1 $2" in
    "verus run") test "$VERUS_Z3_PATH" = "$PWD/.verus/z3/z3" ;;
    "kani exec")
        test "$(command -v z3)" = "$PWD/tools/kani/z3"
        test "$CABOCHON_KANI_Z3" = "$PWD/.verus/z3/z3"
        result=$(CABOCHON_KANI_Z3="$PWD/tests/fixtures/solver-probe.sh" z3 -smt2 "path with spaces")
        test "$result" = "smt.bv.solver=2"
        ;;
esac
printf '%s\n' "$*"
