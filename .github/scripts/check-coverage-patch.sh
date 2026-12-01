#!/usr/bin/env bash
set -euo pipefail

case "$GITHUB_EVENT_NAME" in
  pull_request) base=$(git rev-parse HEAD^1) ;;
  merge_group) base="${MERGE_GROUP_BASE:?missing merge queue coverage base}" ;;
  *) echo "Patch coverage requires a pull request or merge group" >&2; exit 2 ;;
esac
git update-ref refs/no-mistakes/coverage-base "$(git rev-parse --verify --end-of-options "${base}^{commit}")"

reports=(.coverage-patch/javascript/lcov.info)
if [[ "$RUST_REQUIRED" == true ]]; then
  reports+=(.coverage-patch/rust/lcov.info .coverage-patch/rust/tests-dir.lcov)
fi
for report in "${reports[@]}"; do
  test -s "$report" || { echo "Missing or empty LCOV report: $report" >&2; exit 1; }
  cat "$report"
  printf '\n'
done > .coverage-patch/merged.lcov

# cargo-llvm-cov writes no record for a Rust file without functions, such as a
# module list or trait signatures. Give each changed one (renames included) an
# empty record so the rule has nothing to test there; files with function bodies
# and no record still fail as unanalyzable.
git diff --name-only --diff-filter=AMR "$base" HEAD | { grep -E '^crates/.*/src/.*\.rs$' || true; } |
  while IFS= read -r file; do
    grep -qxF "SF:$PWD/$file" .coverage-patch/merged.lcov && continue
    perl -0777 -ne 'exit(/\bfn\s+(?:r#)?\w+\s*(?:<[^{};]*>)?\s*(\((?:[^()]|(?1))*\))(?:[^;{}\[\]]|(\[(?:[^\[\]]|(?2))*\]))*\{|macro_rules!/ ? 0 : 1)' "$file" && continue
    printf 'SF:%s\nend_of_record\n' "$PWD/$file"
  done >> .coverage-patch/merged.lcov

cli=.coverage-patch/runtime/no-mistakes
chmod +x "$cli"
"$cli" check --root "$PWD" --config .github/coverage-patch.yml --format json --profile ci --timings --progress
