#!/bin/bash
set -u
alpha=(1); beta=(2); gamma=(3); keep=(4)
case "$target" in
  alpha) : ;&
  beta) : ;&
  gamma) unset "$target" ;;
  *) : ;&
  delta) unset "$target" ;;
esac
printf '%s\n' "${alpha[@]}"
case "$target" in
  alpha) exit 1 ;;&
esac
case "$target" in
  *) exit 1 ;;
  beta) unset "$target" ;;
esac
printf '%s\n' "${keep[@]}"
