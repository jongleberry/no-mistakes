#!/usr/bin/env bash
set -u
entries=()
if ! while read -r entry; do
  printf "%s" "${entries[@]}"
  entries+=("$entry")
done < "$1"; then
  exit 1
fi
printf '%s\n' "${entries[@]}"

values=(ready)
if ! while read -r line; do
  printf '%s\n' "${values[@]}"
  values=()
done < "$1"; then
  exit 2
fi
