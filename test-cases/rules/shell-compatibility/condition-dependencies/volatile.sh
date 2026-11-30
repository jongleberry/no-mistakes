#!/bin/bash
set -u
items=()
if [[ "$PWD" == /tmp ]]; then items=(x); fi
cd /tmp
if [[ "$PWD" == /tmp ]]; then : "${items[@]}"; fi
