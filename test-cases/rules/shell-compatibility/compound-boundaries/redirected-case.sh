#!/bin/bash
set -u
output=/dev/null/blocked
stop() {
    case x in
        *) exit 1 ;;
    esac >"$output"
}
items=()
if [[ ${#items[@]} -eq 0 ]]; then stop; fi
printf '%s\n' "${items[@]}"
