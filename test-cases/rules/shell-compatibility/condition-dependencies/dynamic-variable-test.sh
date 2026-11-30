#!/bin/bash
set -u
target=flag
items=()
if [[ -v "$target" ]]; then items=(x); fi
flag=1
if [[ -v "$target" ]]; then : "${items[@]}"; fi
