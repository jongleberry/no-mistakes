#!/bin/bash
set -u
items=()
fill() { items=(seed); } >"$output"
if [[ "$mode" == yes ]]; then fill; fi
if [[ "$mode" == yes ]]; then printf '%s\n' "${items[@]}"; fi
items=()
fill_explicit() { items=(seed); }
if [[ "$mode" == yes ]]; then fill_explicit >"$output"; fi
if [[ "$mode" == yes ]]; then printf '%s\n' "${items[@]}"; fi
