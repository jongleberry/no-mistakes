#!/bin/bash
set -u
idx=0
modes=(no yes)
items=()
if [[ "${modes[idx]}" == yes ]]; then items=(x); fi
idx=1
if [[ "${modes[idx]}" == yes ]]; then : "${items[@]}"; fi
nested_items=()
nested_idx=0
if [[ "${modes[${indices[nested_idx]}]}" == yes ]]; then nested_items=(ready); fi
nested_idx=1
if [[ "${modes[${indices[nested_idx]}]}" == yes ]]; then : "${nested_items[@]}"; fi
