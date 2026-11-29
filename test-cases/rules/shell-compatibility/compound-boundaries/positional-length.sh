#!/bin/bash
set -u
set -- text a b c d e f g h tenth
items=()
let "${#1}"
[[ "${#10}" -gt 0 ]]
printf '%s\n' "${items[@]}"
