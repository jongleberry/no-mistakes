#!/bin/bash
set -u
items=()
table=(seed)
expr='items[0]=1'
read -p 'table[expr]' reply <<< record
printf '%s\n' "${items[@]}"
read 'table[expr]'
printf '%s\n' "${items[@]}"
