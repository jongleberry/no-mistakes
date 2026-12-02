#!/usr/bin/env bash
set -u
filled=()
marker=1 export filled=present
printf '%s\n' "${filled[@]}"
empty=()
marker=1 printf '%s\n' empty=present
printf '%s\n' "${empty[@]}"
