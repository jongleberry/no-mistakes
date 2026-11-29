#!/bin/bash
set -u
items=()
flag=0
if [[ $flag == 1 ]]; then items=(seed); fi
{ items=(seed); } >"/dev/null/$((flag=1))"
if [[ $flag == 1 ]]; then printf '%s\n' "${items[@]}"; fi
