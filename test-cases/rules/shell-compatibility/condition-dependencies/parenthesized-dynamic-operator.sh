#!/bin/bash
set -u
items=()
op=-nt
left=first
right=second
[ \( "$left" "$op" "$right" \) ] && items=(seed)
touch -- "$left"
[ \( "$left" "$op" "$right" \) ] && printf '%s\n' "${items[@]}"
