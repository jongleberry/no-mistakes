#!/bin/bash
set +u
enabled_then_disabled() { target_enabled; set +u; }
disabled_then_enabled() { target_disabled; set -u; }
explicitly_disabled() { set +u; target_explicitly_disabled; }
target_enabled() { local -a enabled=(); printf '%s\n' "${enabled[@]}"; }
target_disabled() { local -a disabled=(); printf '%s\n' "${disabled[@]}"; }
target_explicitly_disabled() { local -a explicit=(); printf '%s\n' "${explicit[@]}"; }
set -u
enabled_then_disabled
disabled_then_enabled
explicitly_disabled
