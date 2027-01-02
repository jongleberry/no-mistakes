#!/usr/bin/env bash
set -u
target=(value)
names=(target)
unused() { names=(other); }
show() { echo "${target[@]}"; }
unset "${names[@]}"
show
