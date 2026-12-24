#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
readonly lib="$here/lib"
bash "$here/push.sh"
source "${lib}/sourced.sh"
"$here/direct-run.sh"
sh $here/unquoted.sh
bash "$(dirname "$0")/inline.sh"
