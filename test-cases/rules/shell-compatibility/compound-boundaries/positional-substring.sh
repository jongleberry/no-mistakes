#!/bin/bash
set -u
set -- text
items=()
offset='items[0]=1'
: "${1:offset}"
printf '%s\n' "${items[@]}"
