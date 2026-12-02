#!/usr/bin/env bash
set -u
arr=()
table=(0 1)
[[ -v 'table[${arr:=1}]' ]]
printf '%s\n' "${arr[@]}"
