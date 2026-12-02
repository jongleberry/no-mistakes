#!/usr/bin/env bash
set -u
items=()
: "$(( $(printf 'items[0]=1'; : ')') ))"
printf '%s\n' "${items[@]}"
