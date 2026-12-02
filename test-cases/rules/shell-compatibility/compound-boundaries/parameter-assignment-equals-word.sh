#!/bin/bash
set -u
direct=()
: "${direct==1}"
printf '%s\n' "${direct[@]}"
indexed=()
table=(0 1)
[[ -v 'table[probe${indexed==1}]' ]]
printf '%s\n' "${indexed[@]}"
