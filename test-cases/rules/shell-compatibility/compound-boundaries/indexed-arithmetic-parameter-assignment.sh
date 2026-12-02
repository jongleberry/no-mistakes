#!/bin/bash
set -u
arr=()
table=1
expr='table[${arr[0]:=0}]'
((expr))
printf '%s\n' "${arr[@]}"
