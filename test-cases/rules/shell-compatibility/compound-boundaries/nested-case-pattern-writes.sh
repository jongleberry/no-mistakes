#!/usr/bin/env bash
set -u
items=(safe)
name=items
write_name='name=0'
case "$name" in
    items)
        case x in
            "$((write_name))") : ;;
        esac
        unset "$name"
        ;;
esac
printf '%s\n' "${items[@]}"
