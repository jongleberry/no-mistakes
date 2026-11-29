#!/bin/bash
set -u
stop() { exit; }
unset() { :; }
unset -f stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"
