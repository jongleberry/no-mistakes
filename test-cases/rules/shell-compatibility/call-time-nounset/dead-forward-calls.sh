#!/bin/bash
set +u
dead_items=()
live_items=()
dead_wrapper() {
    local -a gate=()
    if [[ ${#gate[@]} -gt 0 ]]; then dead_target; fi
}
live_wrapper() {
    local -a gate=(ready)
    if [[ ${#gate[@]} -gt 0 ]]; then live_target; fi
}
dead_target() { printf '%s\n' "${dead_items[@]}"; }
live_target() { printf '%s\n' "${live_items[@]}"; }
set -u
dead_wrapper
live_wrapper
