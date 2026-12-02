#!/usr/bin/env bash
set -u
items=()
gate=(seed)
if [[ ${#gate[@]} -eq 0 ]]; then
    dormant() { :; } >"${items[@]}"
fi
