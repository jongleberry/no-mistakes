#!/bin/bash
set -u
arr=(ok)
(
    run() { clear_arr; }
    clear_arr() { arr=(); }
    run
    printf '%s\n' "${arr[@]}"
)
printf '%s\n' "${arr[@]}"
