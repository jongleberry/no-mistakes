#!/bin/bash
set -u
items=()
if [[ "$mode" == off ]]; then
    :
elif [[ ${#items[@]} -gt 0 ]]; then
    printf '%s\n' "${items[@]}"
fi
printf '%s\n' "${items[@]}"
