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
concatenated=()
suffix=p
dep=0
if [[ de"$suffix" -gt 0 ]]; then concatenated=(ok); fi
dep=1
if [[ de"$suffix" -gt 0 ]]; then printf '%s\n' "${concatenated[@]}"; fi
stable=()
if [[ "$dep" -gt 0 ]]; then stable=(ok); fi
if [[ "$dep" -gt 0 ]]; then printf '%s\n' "${stable[@]}"; fi
