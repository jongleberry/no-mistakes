#!/usr/bin/env bash
set -u
items=(start)
if while read -r item; do
  printf '%s\n' "${items[@]}"
  items=()
done < "$1"; then
  :
elif ! until read -r item; do
  break
done; then
  :
fi

if ! while read -r item; do
  echo "done"
done < "$1"; then
  exit 1
fi
