#!/bin/bash
set -u
items=(seed)
(
    clear_items() { items=(); }
    clear_items
    printf '%s\n' "${items[@]}"
)
clear_items 2>/dev/null || :
printf '%s\n' "${items[@]}"
