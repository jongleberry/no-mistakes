#!/usr/bin/env bash
set -u
TARGET=(value)
show() { echo "${TARGET[@]}"; }
declare -u names
names=(target)
unset "${names[@]}"
show
