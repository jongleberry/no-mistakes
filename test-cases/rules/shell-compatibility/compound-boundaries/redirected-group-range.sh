#!/bin/bash
set -u
from_alias=()
flag=0
expr='flag=1'
if [[ $flag == 1 ]]; then
    from_alias=(seed)
else
    { :; } >&"$((expr))"
fi
if [[ $flag == 1 ]]; then printf '%s\n' "${from_alias[@]}"; fi
direct=()
direct_flag=0
if [[ $direct_flag == 1 ]]; then
    direct=(seed)
else
    { :; } >&"$((direct_flag=1))"
fi
if [[ $direct_flag == 1 ]]; then printf '%s\n' "${direct[@]}"; fi
