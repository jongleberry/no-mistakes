#!/usr/bin/env bash
set -u
arr=()
expr=0
declare -p -l expr
((expr))
printf '%s\n' "${arr[@]}"
