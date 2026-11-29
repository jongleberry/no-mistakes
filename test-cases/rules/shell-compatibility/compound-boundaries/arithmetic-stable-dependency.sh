#!/bin/bash
set -u
flag=0
expr=flag
alias=expr
items=()
if (( alias )); then items=(seed); fi
if (( alias )); then printf '%s\n' "${items[@]}"; fi
