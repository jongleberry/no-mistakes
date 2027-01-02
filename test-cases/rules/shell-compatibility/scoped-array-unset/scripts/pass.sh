#!/usr/bin/env bash
set -u
keep=(value)
names=(other)
unused() { local -u names; names=(keep); }
show() { echo "${keep[@]}"; }
unset "${names[@]}"
show
