#!/bin/bash
set +u
direct=()
through_helper=()
skipped=()
opt_out=()
enable_nounset() { set -u; }
use_direct() { printf '%s\n' "${direct[@]}"; }
use_after_helper() { printf '%s\n' "${through_helper[@]}"; }
use_uncalled() { printf '%s\n' "${skipped[@]}"; }
use_without_nounset() {
    set +u
    printf '%s\n' "${opt_out[@]}"
}
set -u
use_direct
set +u
enable_nounset
use_after_helper
use_without_nounset
