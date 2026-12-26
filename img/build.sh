#!/usr/bin/env bash
# The slow command in the README's demo. It builds nothing, but it takes its time.
step() { sleep "$1"; printf '\e[2m%s\e[0m' "$2"; }
step 0.5 $'Fetching left-pad\n'
step 0.8 $'Fetching 1,203 things left-pad needs\n'
step 2.5 $'Compiling utils\n'
step 3.0 $'Compiling utils2\n'
step 6.4 $'Compiling utils-final-FINAL\n'
step 3.5 'Linking '
for _ in {1..23}; do step 0.79 .; done
step 0.5 $' done\n'
