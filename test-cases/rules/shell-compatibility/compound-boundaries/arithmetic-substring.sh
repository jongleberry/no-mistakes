#!/bin/bash
set -u
items=()
text=ny
dep=0
offset=dep
if [[ "${text:offset:1}" == y ]]; then items=(seed); fi
dep=1
if [[ "${text:offset:1}" == y ]]; then printf '%s\n' "${items[@]}"; fi
