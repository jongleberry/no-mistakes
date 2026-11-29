#!/bin/bash
set -u
stop() { exit; }
unset -nf stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"
stop_invalid() { exit; }
unset -fx stop_invalid
invalid=()
[[ ${#invalid[@]} -eq 0 ]] && stop_invalid
printf '%s\n' "${invalid[@]}"
