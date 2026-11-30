#!/bin/bash
set +u
filled=()
empty=()
quoted=()
read_filled() { printf '%s\n' "${filled[@]}"; }
read_empty() { printf '%s\n' "${empty[@]}"; }
read_quoted() ( printf '%s\n' "${quoted[@]}"; )
wrapper() {
    filled=(ready)
    read_filled
    read_empty
}
set -u
wrapper
'read_quoted'
