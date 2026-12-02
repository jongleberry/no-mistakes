#!/bin/bash
set -u
before=()
write_before='before[0] = 1'
printf '%s\n' "${before[@]}" "$((write_before))"
after=()
write_after='after[0] = 1'
printf '%s\n' "$((write_after))" "${after[@]}"
