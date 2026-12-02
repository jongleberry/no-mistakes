#!/bin/bash
set -u
items=()
dep=0
expr=de
expr+=p
if (( expr )); then items=(seed); fi
dep=1
if (( expr )); then printf '%s\n' "${items[@]}"; fi
appended=()
write_append=appen
write_append+='ded[0] = 1'
(( write_append ))
printf '%s\n' "${appended[@]}"
