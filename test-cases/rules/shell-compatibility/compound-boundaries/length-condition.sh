#!/usr/bin/env bash
set -u
arr=()
text=RANDOM
if [[ ${#text} -gt 0 ]]; then arr=(ok); fi
if [[ ${#text} -gt 0 ]]; then
    printf '%s\n' "${arr[@]}"
fi
