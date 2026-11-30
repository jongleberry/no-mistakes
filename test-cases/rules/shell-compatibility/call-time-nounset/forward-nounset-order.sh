#!/bin/bash
set +u
helper_last=()
wrapper_last=()
helper_then_noop=()
noop_then_helper=()
enable_last() { set +u; enable; }
disable_last() { enable; set +u; }
enable_then_noop() { enable; noop; }
noop_then_enable() { noop; enable; }
enable() { set -u; }
noop() { :; }
enable_last
printf '%s\n' "${helper_last[@]}"
set +u
disable_last
printf '%s\n' "${wrapper_last[@]}"
set +u
enable_then_noop
printf '%s\n' "${helper_then_noop[@]}"
set +u
noop_then_enable
printf '%s\n' "${noop_then_helper[@]}"
set +u
early_return=()
return_before_disable() {
    set +u
    enable_forward
    if test "$flag" = yes; then return; fi
    set +u
}
enable_forward() { set -u; }
return_before_disable
printf '%s\n' "${early_return[@]}"
