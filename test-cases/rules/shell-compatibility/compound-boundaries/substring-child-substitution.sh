#!/usr/bin/env bash
set -u
arr=()
text=xx
expr='arr[0]=1'
: "${text:$(printf 0; : '}') + expr}"
printf '%s\n' "${arr[@]}"
