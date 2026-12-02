#!/bin/bash
set -u
items=()
expr='items[0]'
expr+='=1'
for unused in value; do
    { :; } >&"$((expr))"
    printf '%s\n' "${items[@]}"
done
