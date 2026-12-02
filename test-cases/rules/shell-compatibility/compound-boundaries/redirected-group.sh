#!/bin/bash
set -u
items=()
flag=0
if (( flag )); then items=(seed); fi
{
    if (( flag )); then printf '%s\n' "${items[@]}"; fi
} >&"$((flag = 1))"
