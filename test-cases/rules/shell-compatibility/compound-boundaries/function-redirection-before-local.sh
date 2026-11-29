#!/bin/bash
set -u
items=()
flag=0
expr='flag=1'
change() { local flag; :; } >&"$((expr))"
if [[ $flag == 1 ]]; then items=(seed); else change; fi
if [[ $flag == 1 ]]; then printf '%s\n' "${items[@]}"; fi
