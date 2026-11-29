#!/bin/bash
set -u
idx=0
modes=(no yes)
items=()
if [[ "${modes[idx]}" == yes ]]; then items=(x); fi
idx=1
if [[ "${modes[idx]}" == yes ]]; then : "${items[@]}"; fi
