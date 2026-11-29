#!/bin/bash
set -u
string_guard=()
mode=RANDOM
n=1
if [[ $mode == RANDOM && n -gt 0 ]]; then string_guard=(ok); fi
if [[ $mode == RANDOM && n -gt 0 ]]; then printf '%s\n' "${string_guard[@]}"; fi
items=()
table=(ok)
expr='items[0]=1'
[[ -R table[expr] ]] || :
printf '%s\n' "${items[@]}"
((expr=0))
printf '%s\n' "${items[@]}"
((expr[0]=0))
printf '%s\n' "${items[@]}"
reader='items[0]=1'
((reader += 1))
printf '%s\n' "${items[@]}"
interpolated=()
expr='interpolated[0]=1, sink'
(( $expr = 0 ))
printf '%s\n' "${interpolated[@]}"
