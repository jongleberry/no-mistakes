#!/usr/bin/env bash
set -euo pipefail

self_unset=(self_unset)
unset "${self_unset[@]}"
echo "${self_unset[@]}"

self_elem=('self_elem[0]')
unset "${self_elem[@]}"
echo "${self_elem[@]}"

target=(x)
drop_target=(target)
unset "${drop_target[@]}"
echo "${target[@]}"

indexed_target=(x y)
drop_elem=('indexed_target[0]')
unset "${drop_elem[@]}"
echo "${indexed_target[@]}"
