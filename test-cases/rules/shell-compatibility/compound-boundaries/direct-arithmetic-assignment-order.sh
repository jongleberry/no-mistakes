#!/bin/bash
set -u
added=() value=$((added[0]=1))
printf '%s\n' "${added[@]}"
value=$((cleared[0]=1)) cleared=()
printf '%s\n' "${cleared[@]}"
