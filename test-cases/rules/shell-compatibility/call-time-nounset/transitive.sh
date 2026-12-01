#!/bin/bash
set +u
through_wrapper=()
through_removed=()
inner() { printf '%s\n' "${through_wrapper[@]}"; }
removed() { printf '%s\n' "${through_removed[@]}"; }
wrapper() { inner; }
removed_wrapper() { removed; }
unset -f removed
set -u
wrapper
removed_wrapper
