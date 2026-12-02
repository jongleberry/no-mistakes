#!/usr/bin/env bash
set -euo pipefail

# Commented-out arithmetic on a continuation line must not hide an empty array.
commented_continuation() {
  local items=()
  local copy=(
    # $((items[0]=1))
    "${items[@]}"
  )
  printf '%s\n' "${copy[@]+"${copy[@]}"}"
}

# Commented-out arithmetic immediately after '(' must also be ignored.
commented_after_open() {
  local items=()
  local copy=(# $((items[0]=1))
    "${items[@]}"
  )
  printf '%s\n' "${copy[@]+"${copy[@]}"}"
}

# Line continuation gluing '#' to a prior word is NOT a comment: arithmetic runs.
glued_hash_runs() {
  local items=()
  local copy=(a\
# $((items[0]=1))
    "${items[@]}"
  )
  printf '%s\n' "${copy[@]+"${copy[@]}"}"
}

# Quoted '#' is NOT a comment: arithmetic inside double quotes still runs.
quoted_hash_runs() {
  local items=()
  local copy=(
    "# $((items[0]=1))"
    "${items[@]}"
  )
  printf '%s\n' "${copy[@]+"${copy[@]}"}"
}
