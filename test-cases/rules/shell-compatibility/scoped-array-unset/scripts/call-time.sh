#!/usr/bin/env bash
set -u
a=(1); b=(2)
names=(a)
cleanup() { unset "${names[@]}"; }
names+=(b)
cleanup
echo "${b[@]}"
