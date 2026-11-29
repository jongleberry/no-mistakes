#!/bin/bash
set -u
items=()
expr='items[0]=1'
value=$((expr)) printf '%s\n' "${items[@]}"
value=$((expr)) items=()
printf '%s\n' "${items[@]}"
items=() value=$((expr))
printf '%s\n' "${items[@]}"
items=()
items=() >"/dev/null/$((expr))"
printf '%s\n' "${items[@]}"
items=()
value=$((expr)) items=() copy=("${items[@]}")
items=()
printf >"/dev/null/$((expr))" '%s\n' "${items[@]}"
items=()
items=$((expr))
printf '%s\n' "${items[@]}"
items=()
items=$((expr)) copy=("${items[@]}")
