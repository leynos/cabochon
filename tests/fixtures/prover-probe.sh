#!/bin/sh
# Record the actual arguments and check solver selection before any tool runs.
set -eu
case "$1 $2" in
    "verus run") test "$VERUS_Z3_PATH" = "$PWD/.verus/z3/z3" ;;
    "kani exec") test "${PATH%%:*}" = "$PWD/.verus/z3" ;;
esac
printf '%s\n' "$*"
