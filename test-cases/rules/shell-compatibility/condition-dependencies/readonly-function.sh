#!/bin/bash
set -u
stop() { exit; }
readonly -f stop
unset -f stop
items=()
[[ ${#items[@]} -eq 0 ]] && stop
printf '%s\n' "${items[@]}"

set +u
enable() { set -u; }
readonly -f 'enable'
unset -f enable
quoted=()
enable
printf '%s\n' "${quoted[@]}"
