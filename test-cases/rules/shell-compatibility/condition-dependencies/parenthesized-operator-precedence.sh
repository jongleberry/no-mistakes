#!/bin/bash
set -u
items=()
op=-nt
[ \( "$op" \) ] && items=(ready)
touch -- '('
[ \( "$op" \) ] && printf '%s\n' "${items[@]}"
