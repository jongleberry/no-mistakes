const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { test } = require("node:test");
const { parse } = require("yaml");
const { linuxFiles, platformFiles } = require("./native-api-files.cjs");
const { isRustInput, isRustSourceInput } = require("./rust-input-scope.cjs");

const repoRoot = path.resolve(__dirname, "../..");
const rule = parse(
  readFileSync(
    path.join(repoRoot, ".ast-grep/rules/no-unscoped-repository-input-read.yml"),
    "utf8",
  ),
);
const SKIPPED = [
  ".oxlintrc.json",
  ".jscpd.json",
  "sgconfig.yml",
  ".ast-grep/rules/example.yml",
  ".test-correspondence-baseline.json",
  "docs/work-evidence/example/validation.json",
  "packages/eslint-plugin-no-mistakes/src/rules/example.js",
  "plugins/no-mistakes/skills/no-mistakes/agents/openai.yaml",
  ".github/workflows/labeler.yml",
  ".github/scripts/native-api-shards.test.cjs",
  ".github/scripts/release-push.sh",
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "vitest.config.js",
];
const INPUTS = [
  "clippy.toml",
  ".config/nextest.toml",
  "tests/js/setup.js",
  "tests/js/compiled-api-runtime.test.js",
  ".no-mistakes.yml",
  ".github/coverage-patch.yml",
  ".crap-baseline.json",
  ".complexity-baseline.json",
  ".github/workflows/release.yml",
  ".github/actions/start-test-postgres/action.yml",
  ".github/scripts/cargo-cache-inputs.cjs",
  ".github/scripts/native-test-archive.cjs",
  ".github/scripts/rust-pr-scope.cjs",
  ".github/scripts/coverage-rustc.sh",
  ".github/scripts/check-coverage-patch.sh",
  ".github/scripts/fixtures/coverage-patch-gate/base/example.json",
  "packages/eslint-plugin-no-mistakes/src/index.js",
  "packages/eslint-plugin-no-mistakes/src/index.d.ts",
  "packages/no-mistakes-linux-x64-gnu/package.json",
  "test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts",
];
const MARKDOWN = /\.(?:mdx?|markdown)$/i;

// Evaluates the rule's `unscoped-input` matcher tree on a quoted Rust string literal.
function matches(node, literal) {
  if (node.regex) return new RegExp(node.regex).test(literal);
  if (node.all) return node.all.every((child) => matches(child, literal));
  if (node.any) return node.any.some((child) => matches(child, literal));
  if (node.not) return !matches(node.not, literal);
  if (node.matches) return matches(rule.utils[node.matches], literal);
  return true;
}
const guardFlags = (repoPath) => matches(rule.utils["unscoped-input"], `"${repoPath}"`);

// spawnSync truncates stdout at 1 MiB by default, which cut the list mid-path and made
// the guard comparison depend on where the cut landed (a bare `fixtures` prefix).
const listing = spawnSync("git", ["-C", repoRoot, "ls-files", "-z"], {
  encoding: "utf8",
  maxBuffer: 256 * 1024 * 1024,
});
assert.equal(listing.error, undefined, "git ls-files must not be truncated");
const tracked = listing.stdout.split("\0").filter(Boolean);

test("the AST guard flags exactly the tracked files the selector skips", () => {
  assert.ok(tracked.length > 1000);
  const disagreements = tracked
    // Markdown under the lint-only snippet tree is an input for the selector but not for the guard.
    .filter((file) => !file.startsWith("test-cases/eslint-snippets/"))
    // The guard allows whole documentation folders; only their Markdown is an input.
    .filter(
      (file) => !/^(docs\/|plugins\/no-mistakes\/skills\/|plugins\/no-mistakes-rules\/)/.test(file),
    )
    // Nested Cargo and toolchain files are inputs at any depth; Rust reads them by crate path.
    .filter(
      (file) =>
        !/\/(?:Cargo\.(?:toml|lock)|rust-toolchain(?:\.toml)?|\.?clippy\.toml)$|\/\.cargo\//.test(
          file,
        ),
    )
    .filter((file) => guardFlags(file) === isRustInput(file));
  assert.deepEqual(disagreements, []);
});

test("the AST guard flags unknown top-level paths and allows Rust inputs", () => {
  for (const file of ["evals/x.json", ".husky/pre-push", "scripts/run-evals.sh", "plan.md"]) {
    assert.equal(guardFlags(`../../${file}`), true, file);
    assert.equal(isRustInput(file), false, file);
  }
  for (const file of ["../../Cargo.toml", "../../crates/x/src/lib.rs", "../../fixtures", ".."]) {
    assert.equal(guardFlags(file), false, file);
  }
});

test("clippy scope is the compile-input subset of the Rust input allowlist", () => {
  for (const file of tracked.filter((name) => !MARKDOWN.test(name))) {
    if (isRustSourceInput(file)) assert.equal(isRustInput(file), true, file);
  }
  for (const file of [
    ".no-mistakes.yml",
    ".github/workflows/ci.yml",
    "packages/no-mistakes/index.js",
  ]) {
    assert.equal(isRustInput(file), true, file);
    assert.equal(isRustSourceInput(file), false, file);
  }
});

for (const file of SKIPPED) {
  test(`allowlist skips ${file}`, () => assert.equal(isRustInput(file), false));
}
for (const file of INPUTS) {
  test(`allowlist runs ${file}`, () => assert.equal(isRustInput(file), true));
}

test("every native API test file is a Rust input", () => {
  for (const file of [...platformFiles, ...linuxFiles]) assert.equal(isRustInput(file), true, file);
});

test("rust-pr-scope skips Rust and every crate job for JS dependency and Vitest config diffs", () => {
  const expected = [
    "rust=false",
    "rust-coverage-packages=[]",
    "rust-lockfile=false",
    "rust-actions-rules=false",
    "rust-invocation=false",
    "rust-complexity=false",
    "rust-coverage=false",
    "rust-postgres=false",
    "rust-rule-kernel=false",
    "rust-queues-rules=false",
    "rust-napi=false",
    "rust-ts-facts=false",
    "",
  ].join("\n");
  for (const input of [
    "M\0pnpm-lock.yaml\0",
    "M\0package.json\0M\0pnpm-workspace.yaml\0M\0vitest.config.js\0",
  ]) {
    const result = spawnSync(process.execPath, [path.join(__dirname, "rust-pr-scope.cjs")], {
      input,
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, expected);
  }
});

test("no-platform-cfg-outside-platform-crate keeps src/tests production files in scope", () => {
  const platformRule = parse(
    readFileSync(
      path.join(repoRoot, ".ast-grep/rules/no-platform-cfg-outside-platform-crate.yml"),
      "utf8",
    ),
  );
  const inScope = (file) =>
    platformRule.files.some((glob) => path.posix.matchesGlob(file, glob)) &&
    !platformRule.ignores.some((glob) => path.posix.matchesGlob(file, glob));
  for (const production of [
    "crates/no-mistakes/src/tests/mod.rs",
    "crates/no-mistakes/src/tests/plan.rs",
    "crates/no-mistakes/src/diagnostics/memory.rs",
    "crates/no-mistakes-napi/src/filesystem.rs",
  ]) {
    assert.equal(inScope(production), true, production);
  }
  for (const ignored of [
    "crates/no-mistakes-invocation/src/platform/fs/unix.rs",
    "crates/no-mistakes/src/tests/args/tests.rs",
    "crates/no-mistakes/src/tests/why_tests.rs",
    "crates/no-mistakes/src/tests/prepared_plan/cross_framework.rs",
    "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
    "crates/no-mistakes-napi/src/tests/check.rs",
  ]) {
    assert.equal(inScope(ignored), false, ignored);
  }
});
