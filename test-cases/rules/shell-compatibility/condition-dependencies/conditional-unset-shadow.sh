#!/bin/bash
set -u
stop() { exit; }
if [[ "$mode" == override ]]; then
    unset() { :; }
fi
unset -f stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"
