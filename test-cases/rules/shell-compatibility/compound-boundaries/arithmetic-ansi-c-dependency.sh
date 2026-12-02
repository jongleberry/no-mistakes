#!/bin/bash
set -u
dep=0
expr=$'d\x65p'
declare alias=$'d\x65p'
items=()
other=()
if (( expr )); then items=(seed); fi
if (( alias )); then other=(seed); fi
dep=1
if (( expr )); then printf '%s\n' "${items[@]}"; fi
if (( alias )); then printf '%s\n' "${other[@]}"; fi
