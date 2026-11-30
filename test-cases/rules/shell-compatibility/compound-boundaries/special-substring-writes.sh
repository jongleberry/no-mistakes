#!/usr/bin/env bash
set -u
set -- value other
first=()
first_offset='first[0]=1'
: "${@:first_offset}"
printf '%s\n' "${first[@]}"
second=()
second_offset='second[0]=1'
: "${*:second_offset}"
printf '%s\n' "${second[@]}"
third=()
third_offset='third[0]=1'
variable=content
content=abcdef
: "${!variable:third_offset}"
printf '%s\n' "${third[@]}"
