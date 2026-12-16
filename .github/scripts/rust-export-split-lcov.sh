#!/usr/bin/env bash
set -euo pipefail

# cargo-llvm-cov invokes this after merging the profiles. Keep its exact
# export arguments, including the object response file and source exclusions.
export LLVM_COV="${LLVM_PROFDATA%/*}/llvm-cov"
if [[ ${1:-} != export ]]; then
  exec "$LLVM_COV" "$@"
fi

# The tests directory needs the CLI as well as the test objects. Its exporter
# reads the same immutable profdata but owns its own filename filter.
node "$(dirname "$0")/export-tests-dir-lcov.mts" \
  "$CARGO_LLVM_COV_TARGET_DIR" "$GITHUB_WORKSPACE" \
  target/llvm-cov/nextest-objects.json target/llvm-cov/tests-dir.lcov &
tests_pid=$!
status=0
"$LLVM_COV" "$@" || status=$?
wait "$tests_pid" || status=$?
exit "$status"
