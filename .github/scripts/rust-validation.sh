#!/usr/bin/env bash
set -euo pipefail

# CI coverage and release validation must compile/run the same test targets.
# Doctests run separately because llvm-cov does not instrument them here.
case "${1:-}" in
  build) extra=(--lib --bins --tests --no-run) ;;
  test) extra=(--lib --bins --tests) ;;
  test-unit) extra=(--lib --bins) ;;
  test-integration-postgres|test-integration-rules|test-integration-query-plans|test-integration-query-other|test-integration-rest) extra=() ;;
  doc) extra=(--doc) ;;
  doc-build) extra=(--lib --tests) ;;
  *) echo 'Usage: rust-validation.sh {build|test|test-unit|test-integration-{postgres|rules|query-plans|query-other|rest}|doc|doc-build}' >&2; exit 2 ;;
esac
if [[ $# != 1 ]]; then
  echo 'Expected exactly one validation mode' >&2
  exit 2
fi
if [[ "$1" == doc-build ]]; then
  # Warms the artifacts `doc` reuses (libs plus dev-dependencies); cargo rejects --doc with --no-run.
  exec cargo build --locked --workspace --all-features "${extra[@]}"
fi
if [[ "$1" == build ]]; then
  exec cargo test --locked --workspace --all-features "${extra[@]}"
fi
if [[ "$1" == doc ]]; then
  if [[ -n "${COVERAGE_PACKAGES:-}" && "${COVERAGE_PACKAGES:-}" != "null" ]]; then
    script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
    # Assign first so a selector failure fails the job instead of reading as an empty selection.
    package_line=$(node "$script_dir/rust-package-args.mts" --doc)
    read -ra package_args <<< "$package_line"
    if [[ ${#package_args[@]} -eq 0 ]]; then
      echo "No selected package has a doctest target; nothing to run."
      exit 0
    fi
  else
    package_args=(--workspace)
  fi
  exec cargo test --locked "${package_args[@]}" --all-features "${extra[@]}"
fi

case "$1" in
  test)
    # Inherited references must never hide snapshots whose tests were deleted.
    references=$(mktemp)
    ;;
  test-unit|test-integration-*)
    references=${RUST_VALIDATION_REFERENCES_FILE:?Set RUST_VALIDATION_REFERENCES_FILE for split tests}
    if [[ "$1" == test-integration-* && ! -f "$references" ]]; then
      echo "Run test-unit successfully before $1 with the same references file" >&2
      exit 2
    fi
    ;;
esac
trap 'rm -f -- "$references"' EXIT
if [[ "$1" == test-unit ]]; then
  : > "$references"
fi
export INSTA_SNAPSHOT_REFERENCES_FILE="$references"
script_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
if [[ "$1" == test-integration-* ]]; then
  # Assign first so a selector failure fails the job instead of reading as an empty phase.
  phase=${1#test-integration-}
  # Both shards select the same Cargo target. libtest applies complementary substring filters.
  if [[ "$phase" == query-* ]]; then phase=queries; fi
  target_line=$(node "$script_dir/rust-integration-targets.mts" "$phase")
  read -ra targets <<< "$target_line"
  for target in "${targets[@]+"${targets[@]}"}"; do
    extra+=(--test "$target")
  done
fi
if [[ ${#extra[@]} -gt 0 ]]; then
  case "$1" in
    test-integration-query-plans) extra+=(-- cli_test_plan_) ;;
    test-integration-query-other) extra+=(-- --skip cli_test_plan_) ;;
  esac
  cargo test --locked --workspace --all-features "${extra[@]}"
else
  echo "This source has no integration test target for $1."
fi
# The last phase audits the references of every phase.
if [[ "$1" != test && "$1" != test-integration-rest ]]; then
  trap - EXIT
  exit 0
fi
node "$script_dir/rust-snapshot-references.mts" "$references"
