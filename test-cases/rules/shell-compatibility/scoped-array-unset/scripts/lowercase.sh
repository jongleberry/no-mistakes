#!/usr/bin/env bash
set -u
target=(value)
declare -l names
cleanup() {
  names=(TARGET)
  unset "${names[@]}"
}
cleanup
echo "${target[@]}"
