#!/usr/bin/env bash
set -euo pipefail

compiler="$1"
shift
args=("$@")
# Compare exact workspace invocations across parallel producers without logging
# compiler arguments. Cargo remains the sole authority on unit freshness.
if [[ -n ${CARGO_PRIMARY_PACKAGE:-} ]]; then
  invocation=$(printf '%s\0' "$compiler" "$@" | sha256sum | cut -d' ' -f1)
  args=(-a -o "${RUNNER_TEMP:?}/nm-coverage-units" -f "coverage-unit ${CARGO_PKG_NAME:?} $invocation %e" "$compiler" "$@")
  compiler=/usr/bin/time
fi
while [[ $# -gt 0 ]]; do
  if [[ "$1" == "--crate-name" && "${2-}" == "no_mistakes_core" ]]; then
    exec flock "${RUNNER_TEMP:?}/nm-coverage-rustc.lock" "$compiler" "${args[@]}"
  fi
  shift
done
exec "$compiler" "${args[@]}"
