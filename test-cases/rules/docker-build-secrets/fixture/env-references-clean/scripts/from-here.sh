#!/usr/bin/env bash
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bash "$here/clean.sh"
bash "$there/push.sh"
if [ -n "$CI" ]; then dir="$here"; fi
bash "$dir/push.sh"
