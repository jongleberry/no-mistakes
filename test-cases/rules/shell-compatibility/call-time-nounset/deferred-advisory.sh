#!/bin/bash
set +u
probe() {
    local -a items=()
    (( items[0] = 1 ))
    printf '%s\n' "${items[@]}"
}
set -u
probe
probe
