#!/usr/bin/env bash
set -euo pipefail

if [[ "$GITHUB_EVENT_NAME" != pull_request ]]; then
  echo "Patch coverage requires a pull request" >&2
  exit 2
fi
base=$(git rev-parse HEAD^1)
git update-ref refs/no-mistakes/coverage-base "$(git rev-parse --verify --end-of-options "${base}^{commit}")"

reports=()
if [[ "${JAVASCRIPT_REQUIRED:-true}" == true ]]; then
  reports+=(
    .coverage-patch/javascript/lcov-1.info
    .coverage-patch/javascript/lcov-2.info
  )
fi
if [[ "${SCRIPTS_COVERAGE_REQUIRED:-true}" == true ]]; then
  reports+=(.coverage-patch/scripts/lcov.info)
fi
if [[ "${RUST_REQUIRED:-false}" == true ]]; then
  reports+=(.coverage-patch/rust/lcov.info)
  if [[ "${RUST_TESTS_DIR_REQUIRED:-false}" == true ]]; then
    reports+=(.coverage-patch/rust/tests-dir.lcov)
  fi
fi
if [[ "${WINDOWS_REQUIRED:-false}" == true ]]; then
  reports+=(
    .coverage-patch/native-windows/rust/lcov.info
    .coverage-patch/native-windows/api/lcov.info
  )
fi
if [[ "${MACOS_REQUIRED:-false}" == true ]]; then
  reports+=(
    .coverage-patch/native-macos/rust/lcov.info
    .coverage-patch/native-macos/api/lcov.info
  )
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
    if grep -qxF "SF:$PWD/$file" .coverage-patch/merged.lcov || grep -qxF "SF:$file" .coverage-patch/merged.lcov; then
      continue
    fi
    perl -0777 -ne 'exit(/\bfn\s+(?:r#)?\w+\s*(?:<[^{};]*>)?\s*(\((?:[^()]|(?1))*\))(?:[^;{}\[\]]|(\[(?:[^\[\]]|(?2))*\]))*\{|macro_rules!/ ? 0 : 1)' "$file" && continue
    printf 'SF:%s\nend_of_record\n' "$PWD/$file"
  done >> .coverage-patch/merged.lcov

cli=.coverage-patch/runtime/no-mistakes
chmod +x "$cli"
report=.coverage-patch/report.json
status=0
"$cli" check --root "$PWD" --config .github/coverage-patch.yml --format json --profile ci --timings --progress >"$report" || status=$?
cat "$report"

# Render annotations and the step summary from the JSON above instead of a second
# `--format github` analysis run: one run keeps stdout JSON for callers and costs
# no extra pass. Annotations go to stderr so stdout stays a single JSON document.
# Escaping matches `check --format github` (plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md#github-annotations).
if command -v jq >/dev/null 2>&1 && jq -e . "$report" >/dev/null 2>&1; then
  jq -r '
    def data: gsub("%"; "%25") | gsub("\r"; "%0D") | gsub("\n"; "%0A");
    def prop: data | gsub(":"; "%3A") | gsub(","; "%2C");
    def single_line: gsub("[\r\n]+"; " ");
    def ranges:
      reduce .[] as $n ([]; if length > 0 and .[-1][1] + 1 == $n
        then .[-1][1] = $n else . + [[$n, $n]] end)
      | map(if .[0] == .[1] then "\(.[0])" else "\(.[0])-\(.[1])" end)
      | join(", ");
    (.rules // []) as $rules
    | (.incomplete // []) as $incomplete
    | (if ($rules | length) > 0 or ($incomplete | length) > 0 then
        "Changed-line coverage failures:",
        ($rules[] |
          if ((.uncoveredLines // []) | length) > 0 then
            "- [\(.rule | single_line)] \(.file | single_line): line(s) \(.uncoveredLines | ranges) (\(.message | single_line))"
          else
            "- [\(.rule | single_line)] \(.file | single_line):\(.line): \(.message | single_line)"
          end),
        ($incomplete[] | "- [incomplete:\(.consumer | single_line)] \(.message | single_line)")
      else empty end),
    ($rules[] |
      "::error file=\(.file | prop),line=\(.line),title=\(.rule | prop)::\((.file + ":" + (.line | tostring) + ": " + .message) | data)"),
    ($incomplete[] |
      "::error title=\(.consumer | prop)::\((.consumer + ": " + .message) | data)")
  ' "$report" >&2 || true
  if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
    jq -r '
      def ranges:
        reduce .[] as $n ([]; if length > 0 and .[-1][1] + 1 == $n
          then .[-1][1] = $n else . + [[$n, $n]] end)
        | map(if .[0] == .[1] then "\(.[0])" else "\(.[0])-\(.[1])" end)
        | join(", ");
      (.rules // []) as $rules
      | if ($rules | length) == 0 and ((.incomplete // []) | length) == 0 then empty else
          "### Changed-line coverage\n",
          "| File | Uncovered changed lines |",
          "| --- | --- |",
          ($rules[] | "| `\(.file)` | \(if ((.uncoveredLines // []) | length) > 0 then (.uncoveredLines | ranges) else "[\(.rule)] line \(.line): \(.message)" end | gsub("\\|"; "\\|")) |"),
          ((.incomplete // [])[] | "| (\(.consumer)) | \(.message | gsub("\\|"; "\\|")) |")
        end
    ' "$report" >>"$GITHUB_STEP_SUMMARY" || true
  fi
fi
exit "$status"
