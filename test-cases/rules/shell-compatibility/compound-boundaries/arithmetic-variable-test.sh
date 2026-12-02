#!/bin/bash
set -u
items=()
table=([1]=present)
dep=0
index=dep
if [[ -v table[index] ]]; then items=(seed); fi
dep=1
if [[ -v table[index] ]]; then printf '%s\n' "${items[@]}"; fi
parameter_items=()
choices=([0]=no [1]=yes)
dep=0
if [[ "${choices[index]}" == yes ]]; then parameter_items=(seed); fi
dep=1
if [[ "${choices[index]}" == yes ]]; then printf '%s\n' "${parameter_items[@]}"; fi
ansi_items=()
targets=(present present)
ansi_expr='ansi_items[0]=1'
[[ -v $'targets[ansi_expr]' ]]
printf '%s\n' "${ansi_items[@]}"
