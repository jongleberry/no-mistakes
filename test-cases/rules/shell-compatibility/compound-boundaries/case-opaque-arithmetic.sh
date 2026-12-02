#!/usr/bin/env bash
set -u
items=(ok)
expr=''
expr+='name=0'
name=items
case "$name" in
    items)
        : "$((expr))"
        unset "$name" || :
        printf '%s\n' "${items[@]}"
        ;;
esac
