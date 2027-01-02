#!/usr/bin/env bash
set -euo pipefail

safe_subshell() (
  local names=(ALPHA BETA GAMMA)
  unset "${names[@]}"
  for name in "${names[@]}"; do
    echo "$name"
  done
)

safe_brace() {
  local names=(ONE TWO)
  unset "${names[@]}"
  echo "${names[@]}"
}

outer=(KEEP)
safe_brace
echo "${outer[@]}"

appended=(FIRST)
appended+=(SECOND)
unset "${appended[@]}"
echo "${appended[@]}"

shadow_outer=(other)
other=(VALUE)
shadow_fn() {
  local shadow_outer=(TEMP)
  unset "${shadow_outer[@]}"
}
shadow_fn
echo "${other[@]}"
