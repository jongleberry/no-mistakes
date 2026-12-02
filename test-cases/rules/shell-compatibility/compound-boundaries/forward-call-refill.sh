#!/bin/bash
set +u
items=(ok)
missing=()
(
    run() {
        set -u
        inspect
        items=(refilled)
    }
    inspect() {
        printf '%s\n' "${missing[@]}"
        items=()
    }
    run
    printf '%s\n' "${items[@]}"
)
