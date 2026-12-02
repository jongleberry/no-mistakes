#!/bin/bash
set -u
items=()
n=$((1))
((n))
printf '%s\n' "${items[@]}"
other=()
declare "m=$((2))"
((m))
printf '%s\n' "${other[@]}"
changed=()
n=$((changed[0]=1))
((n))
printf '%s\n' "${changed[@]}"
concatenated=()
suffix='concatenated[0]=1'
expr=$((1)),suffix
((expr))
printf '%s\n' "${concatenated[@]}"
