#!/bin/bash
set -u
items=()
fill() {
    return >/dev/null
    items=(seed)
}
fill
printf '%s\n' "${items[@]}"

safe() {
    never=()
    [[ ${#never[@]} -eq 0 ]] && return "$rc"
    printf '%s\n' "${never[@]}"
}

possibly_many_arguments() {
    possibly_empty=()
    [[ ${#possibly_empty[@]} -eq 0 ]] && return "$@"
    printf '%s\n' "${possibly_empty[@]}"
}
