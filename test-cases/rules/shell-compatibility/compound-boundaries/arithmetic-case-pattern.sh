#!/bin/bash
set -u
items=()
expr='items[0] = 1'
case x in "$((expr))") : ;; esac
printf '%s\n' "${items[@]}"
items=()
case x in probe="${items[@]}"|"$((expr))") : ;; esac
items=()
case x in *|"$((expr))") : ;; esac
printf '%s\n' "${items[@]}"
guarded=()
flag=${1:-0}
expr='flag=1'
if [[ $flag == 1 ]]; then
    guarded=(ok)
else
    case x in *|"$((expr))") : ;; esac
fi
if [[ $flag == 1 ]]; then printf '%s\n' "${guarded[@]}"; fi
