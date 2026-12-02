#!/bin/bash
set -u
flag=0
expr=(flag)
items=()
if (( expr )); then items=(seed); fi
flag=1
if (( expr )); then printf '%s\n' "${items[@]}"; fi

declare -a options=(flag 0)
other=()
if (( options )); then other=(seed); fi
flag=0
if (( options )); then printf '%s\n' "${other[@]}"; fi
