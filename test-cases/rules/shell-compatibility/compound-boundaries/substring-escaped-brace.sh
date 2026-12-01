#!/usr/bin/env bash
set -u
arr=()
text=xx
offset=0
expr='arr[0]=1'
: "${text:${offset:-\}} + expr}"
printf '%s\n' "${arr[@]}"
