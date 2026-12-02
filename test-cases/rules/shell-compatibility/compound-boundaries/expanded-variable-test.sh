#!/usr/bin/env bash
set -u
arr=()
table=([1]=present)
dep=0
index=dep
target='table[index]'
if [[ -v "$target" ]]; then arr=(ok); fi
dep=1
if [[ -v "$target" ]]; then
    printf '%s\n' "${arr[@]}"
fi
