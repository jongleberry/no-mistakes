#!/usr/bin/env bash
set -u
arr=()
table=(present present)
test -v 'table[arr[0]=1]'
printf '%s\n' "${arr[@]}"
