#!/bin/bash
set -u
items=()
flag=0
printf '%s\n' flag=RANDOM
if (( flag )); then items=(seed); fi
if (( flag )); then printf '%s\n' "${items[@]}"; fi
volatile_items=()
export volatile_flag=RANDOM
if (( volatile_flag )); then volatile_items=(seed); fi
if (( volatile_flag )); then printf '%s\n' "${volatile_items[@]}"; fi
