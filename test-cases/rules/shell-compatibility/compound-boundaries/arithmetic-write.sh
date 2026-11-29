#!/bin/bash
set -u
items=()
assignment='items[0] = 1'
alias=assignment
(( alias ))
printf '%s\n' "${items[@]}"
another=()
write_inline='another[0] = 1'
: "$(( write_inline ))"
printf '%s\n' "${another[@]}"
prefixed=()
write_prefixed='prefixed[0] = 1'
TMP=1 let write_prefixed
printf '%s\n' "${prefixed[@]}"
