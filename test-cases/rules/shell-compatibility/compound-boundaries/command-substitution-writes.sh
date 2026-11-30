#!/usr/bin/env bash
set -u
modern=()
modern_write='modern[0]=1'
printf '%s\n' "$(echo $((modern_write)))" "${modern[@]}"
legacy=()
legacy_write='legacy[0]=1'
printf '%s\n' "`echo $((legacy_write))`" "${legacy[@]}"
direct=()
direct_write='direct[0]=1'
printf '%s\n' "$((direct_write))" "${direct[@]}"
