#!/bin/bash
set +u
items=()
wrapper() {
    set -u
    if test "$flag" = yes; then return; fi
    disable
    set -u
}
disable() { set +u; }
wrapper
printf '%s\n' "${items[@]}"
set +u
control=()
last_disable() {
    set -u
    later_disable
}
later_disable() { set +u; }
last_disable
printf '%s\n' "${control[@]}"
