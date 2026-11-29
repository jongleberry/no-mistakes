#!/bin/bash
set -u
items=()
expr='items[0]=1'
[[ ex"pr" -gt 0 ]]
printf '%s\n' "${items[@]}"
guarded=()
dep=0
alias=dep
if [[ al"ias" -gt 0 ]]; then guarded=(seed); fi
dep=1
if [[ al"ias" -gt 0 ]]; then printf '%s\n' "${guarded[@]}"; fi
