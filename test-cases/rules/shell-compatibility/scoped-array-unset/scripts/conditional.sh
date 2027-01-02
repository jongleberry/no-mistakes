#!/usr/bin/env bash
set -u
target=(value)
show() { echo "${target[@]}"; }
names=(target)
false && { names=(other); }
unset "${names[@]}"
show
