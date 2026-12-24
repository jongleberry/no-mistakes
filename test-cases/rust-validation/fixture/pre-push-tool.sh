#!/bin/sh
# Stands in for each tool the pre-push hook runs, and records how it was called.
printf '%s %s\n' "$(basename "$0")" "$*" >>"$PRE_PUSH_LOG"
