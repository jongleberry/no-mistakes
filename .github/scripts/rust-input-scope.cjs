// Allowlist of repository paths that Rust validation reads. See docs/development/ci-builds.md.
// The AST rule .ast-grep/rules/no-unscoped-repository-input-read.yml keeps this list in step with
// the repository paths that Rust sources read, and rust-input-scope.test.cjs checks the two agree.

const { readFileSync } = require("node:fs");
const { join } = require("node:path");
const { extraOwnersForPath, isRustIndependentPath } = require("./rust-crate-scope.cjs");

const MARKDOWN = /\.(?:mdx?|markdown)$/i;
const RUST_MARKDOWN_PREFIXES = readFileSync(join(__dirname, "rust-markdown-inputs.txt"), "utf8")
  .trim()
  .split(/\r?\n/);
const RUST_TREES = ["crates/", "fixtures/", "test-cases/"];

// Inputs of the Rust build and of clippy, at any depth.
const COMPILE_INPUTS = [
  /\.rs$/,
  /(^|\/)Cargo\.(?:toml|lock)$/,
  /(^|\/)rust-toolchain(?:\.toml)?$/,
  /(^|\/)\.?clippy\.toml$/,
  /(^|\/)\.cargo\//,
];

// Other files the Rust, coverage, standalone and native jobs read.
const VALIDATION_FILES = new Set([
  ".no-mistakes.yml",
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "vitest.config.js",
  ".github/coverage-patch.yml",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".github/scripts/fixtures/rust-coverage-timings.json",
  "packages/eslint-plugin-no-mistakes/src/index.js",
  "packages/eslint-plugin-no-mistakes/src/index.d.ts",
]);
const VALIDATION_PREFIXES = [
  ".config/",
  ".github/actions/",
  ".github/scripts/fixtures/coverage-patch-gate/",
];
const NATIVE_PACKAGE = /^packages\/no-mistakes(?:-[^/]+)?\//;
// Scripts the gated jobs run; their `.test.` files run in the ungated source policy job.
const CI_SCRIPT =
  /^\.github\/scripts\/(?!fixtures\/)(?![^/]*\.test\.)(?:build-artifact-source|build-native|cargo-|check-coverage-patch|coverage-|discard-coverage-cache|download-native-runtime|native[-_]|drop-rust-test-executables|export-tests-dir-lcov|libtest-argv-runner|nextest|postgres-source-identities|pr-diff-scope|push-diff-base|report-native|rust-|smoke|standalone-|tests-gate|with-resource-samples|workflow-contract|vitest-native-api)[^/]*$/;

// Inputs of the Rust build and clippy.
function isRustSourceInput(path) {
  return (
    extraOwnersForPath(path).length > 0 ||
    COMPILE_INPUTS.some((pattern) => pattern.test(path)) ||
    (RUST_TREES.some((prefix) => path.startsWith(prefix)) && !isRustIndependentPath(path))
  );
}

// Every input of Rust validation. Markdown counts only under the Rust-read folders.
function isRustInput(path) {
  if (extraOwnersForPath(path).length > 0) return true;
  if (MARKDOWN.test(path)) return RUST_MARKDOWN_PREFIXES.some((prefix) => path.startsWith(prefix));
  return (
    isRustSourceInput(path) ||
    VALIDATION_FILES.has(path) ||
    VALIDATION_PREFIXES.some((prefix) => path.startsWith(prefix)) ||
    NATIVE_PACKAGE.test(path) ||
    CI_SCRIPT.test(path)
  );
}

module.exports = { RUST_MARKDOWN_PREFIXES, isRustInput, isRustSourceInput };
