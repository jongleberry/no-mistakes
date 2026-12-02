#!/bin/bash
set -u
items=(seed)
case "$target" in
    items)
        consume() (
            unset "$target"
            printf '%s\n' "${items[@]}"
        )
        ;;
esac
