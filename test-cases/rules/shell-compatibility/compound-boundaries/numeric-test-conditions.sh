#!/bin/bash
set -u
count=1
bracket=()
if [ "${count:-0}" -gt 0 ]; then bracket=(seed); fi
if [ "${count:-0}" -gt 0 ]; then printf '%s\n' "${bracket[@]}"; fi
builtin=()
if ! test "${count:-0}" -eq 0; then builtin=(seed); fi
if ! test "${count:-0}" -eq 0; then printf '%s\n' "${builtin[@]}"; fi
arithmetic=()
if [[ "${count:-0}" -gt 0 ]]; then arithmetic=(seed); fi
if [[ "${count:-0}" -gt 0 ]]; then printf '%s\n' "${arithmetic[@]}"; fi
