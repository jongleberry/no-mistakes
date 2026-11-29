#!/bin/bash
set -u
stop() { exit; }
unset -nf stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"
