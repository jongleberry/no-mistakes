#!/usr/bin/env bash
set -u
arr=()
table=(0 1)
expr='table[${arr:=1}]'
((expr))
printf '%s\n' "${arr[@]}"
