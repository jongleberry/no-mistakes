#!/bin/bash
set -u
items=()
mask=36#RANDOM
if ((mask)); then items=(seed); fi
if ((mask)); then printf '%s\n' "${items[@]}"; fi
