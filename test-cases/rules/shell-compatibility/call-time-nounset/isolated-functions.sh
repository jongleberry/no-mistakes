#!/bin/bash
set +u
isolated_items=()
disabled_items=()
caller_items=()
outside_items=()
show_isolated() ( printf '%s\n' "${isolated_items[@]}"; )
show_disabled() ( set +u; printf '%s\n' "${disabled_items[@]}"; )
enable_isolated() ( set -u; )
set -u
show_isolated
show_disabled
printf '%s\n' "${caller_items[@]}"
set +u
enable_isolated
printf '%s\n' "${outside_items[@]}"
forward_items=()
forward_wrapper() { show_forward; }
show_forward() ( printf '%s\n' "${forward_items[@]}"; )
set -u
forward_wrapper
