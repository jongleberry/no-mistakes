#!/bin/bash
set +u
filled=()
emptied=(ready)
read_filled() { printf '%s\n' "${filled[@]}"; }
read_emptied() { printf '%s\n' "${emptied[@]}"; }
read_local() { local -a filled=(); printf '%s\n' "${filled[@]}"; }
reset_filled() { filled=(); printf '%s\n' "${filled[@]}"; }
filled=(ready)
emptied=()
set -u
read_filled
read_emptied
read_local
reset_filled
