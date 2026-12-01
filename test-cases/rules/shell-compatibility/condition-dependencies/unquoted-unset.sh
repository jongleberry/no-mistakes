#!/bin/bash
set -u
items=(seed)
IFS=m
case "$target" in
    items) unset $target ;;
esac
printf '%s\n' "${items[@]}"
