#!/usr/bin/env bash
set -u
installer() { nested() { :; }; }
gate=(seed)
if [[ ${#gate[@]} -eq 0 ]]; then
  installer
fi
