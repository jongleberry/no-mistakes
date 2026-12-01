#!/bin/bash
set +u
items=()
show() ( printf '%s\n' "${items[@]}"; )
set -u
mapfile -c 1 -C show lines <<< record
