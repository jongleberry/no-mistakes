#!/bin/bash
set -u
before=()
printf '%s\n' "${before[@]}$((before[0]=1))"
after=()
printf '%s\n' "$((after[0]=1))${after[@]}"
alias_before=()
write_before='alias_before[0] = 1'
printf '%s\n' "${alias_before[@]}$((write_before))"
alias_after=()
write_after='alias_after[0] = 1'
printf '%s\n' "$((write_after))${alias_after[@]}"
literal_before=()
out=("${literal_before[@]}" "$((literal_before[0]=1))")
literal_after=()
out=("$((literal_after[0]=1))" "${literal_after[@]}")
