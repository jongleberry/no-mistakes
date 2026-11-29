#!/bin/bash
set -u
items=()
table=([1]=present)
dep=0
index=dep
if [[ -v table[index] ]]; then items=(seed); fi
dep=1
if [[ -v table[index] ]]; then printf '%s\n' "${items[@]}"; fi
