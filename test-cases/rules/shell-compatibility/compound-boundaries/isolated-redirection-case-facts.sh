#!/bin/bash
set -u
items=(ok)
target=${1:-items}
expr='target=1'
case "$target" in
    items)
        ( : ) >&"$((expr))"
        unset "$target"
        printf '%s\n' "${items[@]}"
        ;;
esac
