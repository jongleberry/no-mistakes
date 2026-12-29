#!/usr/bin/env bash
set -euo pipefail

if [[ -z ${LYCHEE_ARGS:-} ]]; then
  echo "run-lychee: LYCHEE_ARGS is required" >&2
  exit 1
fi
if [[ -z ${LYCHEE_REPORT:-} ]]; then
  echo "run-lychee: LYCHEE_REPORT is required" >&2
  exit 1
fi

work_dir=$(mktemp -d "${TMPDIR:-/tmp}/run-lychee.XXXXXX")
trap 'rm -rf -- "$work_dir"' EXIT
temporary="$work_dir/out.md"

set +e
# set -f: without globstar, bash rewrites docs/**/*.md to one directory level.
set -f
eval "lychee --mode task --format markdown --output \"$temporary\" $LYCHEE_ARGS"
status=$?
set -e

if [[ ! -f $temporary ]]; then
  echo "No output. Check pipeline run to see if lychee panicked." > "$temporary"
fi

should_fail_because_empty=false
if [[ ${LYCHEE_FAIL_IF_EMPTY:-false} == true ]] && grep -E 'Total[[:space:]]+\|[[:space:]]+0' "$temporary"; then
  echo "No links were found. This usually indicates a configuration error." >> "$temporary"
  echo "If this was expected, set 'failIfEmpty: false' in the args." >> "$temporary"
  should_fail_because_empty=true
fi

mkdir -p -- "$(dirname -- "$LYCHEE_REPORT")"
cat "$temporary" > "$LYCHEE_REPORT"
if [[ -n ${GITHUB_REPOSITORY:-} && -n ${GITHUB_RUN_ID:-} ]]; then
  echo "[Full Github Actions output](https://github.com/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID?check_suite_focus=true)" >> "$LYCHEE_REPORT"
fi

cat "$temporary"
echo
if [[ -n ${GITHUB_STEP_SUMMARY:-} ]]; then
  cat "$temporary" >> "$GITHUB_STEP_SUMMARY"
fi

if [[ $should_fail_because_empty == true ]]; then
  exit 1
fi
exit "$status"
