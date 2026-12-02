#!/usr/bin/env bash
set -u
arr=()
table=([1]=present)
expr='arr[0]=1'
target='table[expr]'
[[ -v "$target" ]] || :
printf '%s\n' "${arr[@]}"
