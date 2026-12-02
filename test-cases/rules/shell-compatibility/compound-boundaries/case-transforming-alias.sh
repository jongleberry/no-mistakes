#!/bin/bash
set -u
lower_items=()
lower_dep=0
declare -rl -- lower_expr=LOWER_DEP
if (( lower_expr )); then lower_items=(ok); fi
lower_dep=1
if (( lower_expr )); then printf '%s\n' "${lower_items[@]}"; fi

upper_items=()
UPPER_DEP=0
typeset -u upper_expr
upper_expr=upper_dep
if (( upper_expr )); then upper_items=(ok); fi
UPPER_DEP=1
if (( upper_expr )); then printf '%s\n' "${upper_items[@]}"; fi
