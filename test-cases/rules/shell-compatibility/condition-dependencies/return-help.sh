#!/bin/bash
set -u
check() {
    local -a items=()
    [[ ${#items[@]} -eq 0 ]] && return '--help'
    printf '%s\n' "${items[@]}"
}
check
