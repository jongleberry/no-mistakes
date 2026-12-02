#!/bin/bash
set -u
(
    items=()
    flag=0
    if [[ $flag == 1 ]]; then items=(seed); fi
    fill() { items=(seed); }
    fill >&"$(((flag=1), 9999))"
    if [[ $flag == 1 ]]; then printf '%s\n' "${items[@]}"; fi
)
