#!/usr/bin/env bash
set -u
arr=(ok)
target=${1:-arr}
expr='target=0'
case "$target" in
    arr)
        dormant() { :; } >"$((expr))"
        unset "$target"
        printf '%s\n' "${arr[@]}"
        ;;
esac
