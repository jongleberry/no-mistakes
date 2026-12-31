// Allowlist of repository paths that Rust validation reads; see docs/development/ci-builds.md.

import { readFileSync } from "node:fs";
import { join } from "node:path";
import { extraOwnersForPath, isRustIndependentPath } from "./rust-crate-scope.mts";

const MARKDOWN = /\.(?:mdx?|markdown)$/i;
const RUST_MARKDOWN_PREFIXES = readFileSync(
  join(import.meta.dirname, "rust-markdown-inputs.txt"),
  "utf8",
)
  .trim()
  .split(/\r?\n/);
const RUST_TREES = ["crates/", "fixtures/", "test-cases/"];

const CARGO_AND_TOOLCHAIN_INPUTS = [
  /(^|\/)Cargo\.(?:toml|lock)$/,
  /(^|\/)rust-toolchain(?:\.toml)?$/,
  /(^|\/)\.cargo\//,
];

// Inputs of the Rust build and of clippy, at any depth.
const COMPILE_INPUTS = [/\.rs$/, ...CARGO_AND_TOOLCHAIN_INPUTS, /(^|\/)\.?clippy\.toml$/];

// Other files the Rust, coverage, standalone and native jobs read.
const VALIDATION_FILES = new Set([
  ".no-mistakes.yml",
  ".github/coverage-patch.yml",
  ".crap-baseline.json",
  ".complexity-baseline.json",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".github/scripts/fixtures/rust-coverage-timings.json",
  "scripts/skill-references.json",
  "packages/eslint-plugin-no-mistakes/src/index.js",
  "packages/eslint-plugin-no-mistakes/src/index.d.ts",
]);
const VALIDATION_PREFIXES = [
  ".config/",
  "tests/js/",
  ".github/actions/",
  ".github/scripts/fixtures/coverage-patch-gate/",
];
const NATIVE_PACKAGE = /^packages\/no-mistakes(?:-[^/]+)?\//;
// Scripts the gated jobs run; their `.test.` files run in the ungated source policy job.
const CI_SCRIPT =
  /^\.github\/scripts\/(?!fixtures\/)(?![^/]*\.test\.)(?:build-artifact-source|build-native|cargo-|check-coverage-patch|coverage-|discard-coverage-cache|download-native-runtime|native[-_]|drop-rust-test-executables|export-tests-dir-lcov|libtest-argv-runner|nextest|postgres-source-identities|pr-diff-scope|push-diff-base|report-native|rust-|smoke|standalone-|tests-gate|verify-packaged-crates|with-resource-samples|workflow-contract|vitest-native-api)[^/]*$/;

const NATIVE_FILES = new Set([
  "crates/no-mistakes-cli/tests/common/saved_fixture.rs",
  ".github/coverage-patch.yml",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".github/workflows/native-build-timings.yml",
]);
const NATIVE_MARKDOWN_PREFIXES = [
  "crates/no-mistakes-invocation/",
  "crates/no-mistakes-napi/",
  "fixtures/invocation/",
  "fixtures/napi/",
  "fixtures/check/aggregate-agents-md-max-size/",
  "fixtures/check-runner/empty/",
  "fixtures/parser-count/signature-impact/",
  "fixtures/test-plan/dotnet-linked-filters/",
  "fixtures/test-plan/dotnet-linked-filters-over-budget/",
  "fixtures/test-plan/native-class-filters/",
  "fixtures/test-plan/test-runner-selector-grouping/",
  "fixtures/tsconfig/paths-precedence/",
  "fixtures/tsconfig/symlink-workspace/",
  "fixtures/codebase/deep-chains-base/",
  "fixtures/codebase/dependencies/bounded-import-closure/",
  "fixtures/gitignore/auto-import-declarations/",
  "fixtures/gitignore/forbidden-dependencies-untracked-resource/",
  "test-cases/codebase-analysis/check-configured-only/fixture/",
  "test-cases/codebase-analysis/vitest-twin-directories/",
  "test-cases/codebase-analysis/vitest-working-directory/fixture/",
  "test-cases/component-alias-and-routes/",
  "test-cases/component-angular-variants/",
  "test-cases/component-forbidden-dep/",
  "test-cases/component-gaps/",
  "test-cases/component-imports/",
  "test-cases/component-script-syntax-error/",
  "test-cases/component-valid-check/",
  "test-cases/integration-tests/declared-deadlines/fixture/",
  "test-cases/rules/forbidden-dependencies/fixture/dotnet-nuget/",
  "test-cases/rules/github-actions-download-integrity/",
  "test-cases/rules/github-actions-docker-host-ports/",
  "test-cases/rules/github-actions-env-policy/",
  "test-cases/rules/github-actions-run-command-policy/",
  "test-cases/rules/postgres-require-query-annotation/fixture/helper-tracing-excluded-roots/",
  "test-cases/rules/production-exports-only-used-by-tests/fixture/native/csharp/",
];
const NATIVE_PREFIXES = [...NATIVE_MARKDOWN_PREFIXES, "tests/js/", ".github/actions/"];
const NATIVE_PATTERNS = [
  ...CARGO_AND_TOOLCHAIN_INPUTS,
  /(^|\/)build\.rs$/,
  NATIVE_PACKAGE,
  CI_SCRIPT,
];

// Inputs of the Rust build and clippy.
function isRustSourceInput(path) {
  return (
    COMPILE_INPUTS.some((pattern) => pattern.test(path)) ||
    (RUST_TREES.some((prefix) => path.startsWith(prefix)) && !isRustIndependentPath(path)) ||
    extraOwnersForPath(path).length > 0
  );
}

// Every input of Rust validation. Markdown counts only under the Rust-read folders.
function isRustInput(path) {
  if (MARKDOWN.test(path)) {
    return RUST_MARKDOWN_PREFIXES.some((prefix) => path.startsWith(prefix));
  }
  return (
    VALIDATION_FILES.has(path) ||
    VALIDATION_PREFIXES.some((prefix) => path.startsWith(prefix)) ||
    NATIVE_PACKAGE.test(path) ||
    CI_SCRIPT.test(path) ||
    isRustSourceInput(path)
  );
}

// Inputs that can alter macOS or Windows native builds, tests, or packaging (#5818).
function isNativeInput(path) {
  if (MARKDOWN.test(path)) {
    return NATIVE_MARKDOWN_PREFIXES.some((prefix) => path.startsWith(prefix));
  }
  return (
    NATIVE_FILES.has(path) ||
    NATIVE_PREFIXES.some((prefix) => path.startsWith(prefix)) ||
    NATIVE_PATTERNS.some((pattern) => pattern.test(path))
  );
}

export { RUST_MARKDOWN_PREFIXES, isNativeInput, isRustInput, isRustSourceInput };
