#!/bin/bash
set -u
stop() { exit; }
readonly -f stop
unset -f stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"
