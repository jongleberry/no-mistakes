#!/bin/bash
set -u
items=()
dep=0
expr[0]=dep
if ((expr)); then items=(seed); fi
dep=1
if ((expr)); then printf '%s\n' "${items[@]}"; fi

more=()
dep=0
declare -a 'other[0]=dep'
if ((other)); then more=(seed); fi
dep=1
if ((other)); then printf '%s\n' "${more[@]}"; fi
