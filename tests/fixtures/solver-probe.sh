#!/bin/sh
# Reject dropped arguments and word splitting in the solver launcher.
set -eu
test "$#" -eq 3
test "$2" = "-smt2"
test "$3" = "path with spaces"
printf '%s\n' "$1"
