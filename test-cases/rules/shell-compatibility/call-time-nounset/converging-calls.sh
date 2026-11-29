#!/bin/bash
set +u
reached=()
skipped=()
leaf() { printf '%s\n' "${reached[@]}"; }
leaf_skipped() { printf '%s\n' "${skipped[@]}"; }
left() { leaf; }
right() { leaf; }
entry() { left; right; }
set -u
entry
if [[ ${#skipped[@]} -gt 0 ]]; then leaf_skipped; fi
