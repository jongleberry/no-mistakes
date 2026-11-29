#!/bin/bash
set -u
flag=0
expr=flag
alias=expr
items=()
if (( alias )); then items=(seed); fi
flag=1
if (( alias )); then printf '%s\n' "${items[@]}"; fi
