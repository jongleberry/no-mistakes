#!/bin/bash
set -u
items=()
dep=0
declare 'expr=dep'
if (( expr )); then items=(seed); fi
dep=1
if (( expr )); then printf '%s\n' "${items[@]}"; fi
declared=()
declare write_declared='declared[0] = 1'
(( write_declared ))
printf '%s\n' "${declared[@]}"
