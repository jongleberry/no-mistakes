#!/bin/bash
set -u
items=(seed)
name=items
expr=''
expr+='name=0'
change() { : "$((expr))"; }
clear_via_name() {
    case "$name" in
        items)
            change
            unset "$name" || :
            ;;
    esac
}
clear_via_name
printf '%s\n' "${items[@]}"
