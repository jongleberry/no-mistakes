#!/bin/bash
set -u
outer() { clear_items() { items=(); }; }
items=(seed)
outer
clear_items
printf '%s\n' "${items[@]}"
