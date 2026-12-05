const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { test } = require("node:test");
const { parse } = require("yaml");
const { rustRequired, triggersRust } = require("./rust-pr-scope.cjs");
const workflow = readFileSync(path.join(__dirname, "../workflows/ci.yml"), "utf8");
const job = (name) => workflow.split(`\n  ${name}:\n`)[1].split(/\n  [a-z][a-z-]*:\n/)[0];

for (const file of [
  "packages/eslint-plugin-no-mistakes/src/rules/example.js",
  "test-cases/eslint-snippets/fixture/example.ts",
  "plugins/no-mistakes-rules/skills/example/SKILL.md",
  "README.md",
  "CONTRIBUTING.md",
  "AGENTS.md",
  "evals/AGENTS.md",
  "evals/prompt.markdown",
  "packages/no-mistakes/README.md",
  "plugins/another-plugin/guide.MDX",
  "plugins/no-mistakes-rules/skills/react-rules/SKILL.md",
  "docs-sibling/example.md",
  ".cargo/README.md",
  "cspell.config.yaml",
  ".lycheeignore",
  "unknown/input.js",
  ".husky/pre-push",
  "evals/x.json",
  ".claude/settings.json",
  ".claude/scheduled_tasks.lock",
  "plan.md",
  ".pr-shepherdrc.yml",
  ".oxlintrc.json",
  "sgconfig.yml",
  ".ast-grep/rules/example.yml",
  ".test-correspondence-baseline.json",
  "docs/work-evidence/example/validation.json",
  "tests/js/example.test.js",
  "packages/eslint-plugin-no-mistakes/src/rules/example.js",
  ".github/workflows/labeler.yml",
  ".github/scripts/native-api-shards.test.cjs",
  ".github/scripts/release-push.sh",
]) {
  test(`non-input skips Rust: ${file}`, () => assert.equal(triggersRust(file), false));
}
for (const file of [
  "crates/no-mistakes/src/lib.rs",
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  ".cargo/config.toml",
  "clippy.toml",
  ".config/nextest.toml",
  ".no-mistakes.yml",
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "vitest.config.js",
  ".github/coverage-patch.yml",
  ".github/workflows/ci.yml",
  ".github/workflows/release.yml",
  ".github/actions/start-test-postgres/action.yml",
  ".github/scripts/cargo-cache-inputs.cjs",
  ".github/scripts/native-test-archive.cjs",
  ".github/scripts/standalone-shards.cjs",
  ".github/scripts/rust-pr-scope.cjs",
  ".github/scripts/coverage-rustc.sh",
  ".github/scripts/check-coverage-patch.sh",
  ".github/scripts/fixtures/coverage-patch-gate/case.json",
  "packages/eslint-plugin-no-mistakes/src/index.js",
  "packages/eslint-plugin-no-mistakes/src/index.d.ts",
  "packages/no-mistakes-linux-x64-gnu/package.json",
  "packages/no-mistakes/index.js",
  "packages/no-mistakes/scripts/github-actions-download-integrity-api.test.js",
  "fixtures/napi/real-addon-dependencies/entry.ts",
  "docs/rules/example.md",
  "docs/example.markdown",
  "docs/node-api.md",
  "plugins/no-mistakes/skills/no-mistakes/SKILL.md",
  "plugins/no-mistakes-rules/skills/github-actions-rules/SKILL.md",
  "crates/AGENTS.md",
  "docs/eslint-rules/example.md",
  "fixtures/check/example.md",
  "test-cases/eslint-snippets/fixture/example.md",
  "test-cases/eslint-snippets/Cargo.toml",
  "packages/eslint-plugin-no-mistakes/build.rs",
  "packages/eslint-plugin-no-mistakes/.cargo/config.toml",
  "test-cases/eslint-snippets/rust-toolchain",
  "test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts",
]) {
  test(`Rust input runs Rust: ${file}`, () => assert.equal(triggersRust(file), true));
}
test("the AST guard and the Rust readers share the selector's Markdown input folders", () => {
  const inputs = readFileSync(path.join(__dirname, "rust-markdown-inputs.txt"), "utf8")
    .trim()
    .split(/\r?\n/);
  const rule = parse(
    readFileSync(
      path.join(__dirname, "../../.ast-grep/rules/no-unscoped-repository-markdown-read.yml"),
      "utf8",
    ),
  );
  const allowed = rule.utils["unscoped-markdown"].all.find(({ not }) => not).not.all[0].regex;
  const prefixes = allowed.match(/\(\?:([^()]+)\)$/)[1].split("|");
  assert.deepEqual(prefixes.sort(), [...inputs].sort());
  for (const directory of inputs) assert.equal(triggersRust(`${directory}example.md`), true);
});

test("empty, mixed, deleted and renamed inputs stay conservative", () => {
  assert.equal(rustRequired([]), true);
  assert.equal(rustRequired([{ path: "README.md" }, { path: "cspell.config.yaml" }]), false);
  assert.equal(rustRequired([{ path: "README.md", status: "D" }]), false);
  assert.equal(rustRequired([{ path: "docs/eslint-rules/example.md", status: "D" }]), true);
  assert.equal(
    rustRequired([{ path: "docs/eslint-rules/example.md" }, { path: "Cargo.lock" }]),
    true,
  );
  const input = "D\0crates/no-mistakes/src/old.rs\0A\0docs/eslint-rules/old.md\0";
  const result = spawnSync(process.execPath, [path.join(__dirname, "rust-pr-scope.cjs")], {
    input,
    encoding: "utf8",
  });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(
    result.stdout,
    [
      "rust=true",
      "rust-coverage-packages=null",
      "rust-standalone=true",
      "rust-lockfile=true",
      "rust-actions-rules=true",
      "rust-invocation=true",
      "rust-complexity=true",
      "rust-coverage=true",
      "rust-postgres=true",
      "rust-rule-kernel=true",
      "rust-napi=true",
      "rust-ts-facts=true",
      "",
    ].join("\n"),
  );
});
function gate(name, results, required, event = "pull_request") {
  const args =
    name === "tests-gate"
      ? [path.join(__dirname, "tests-gate.cjs")]
      : ["-e", job(name).match(/node -e '([^']+)'/)[1]];
  return spawnSync(process.execPath, args, {
    encoding: "utf8",
    env: {
      ...process.env,
      RESULTS: JSON.stringify(results),
      RUST_REQUIRED: required,
      MACOS_REQUIRED: required,
      WINDOWS_REQUIRED: required,
      MACOS_EVENT: event,
    },
  });
}
for (const [name, allowed, forbidden] of [
  ["quality", "quality-rust", "quality-js"],
  ["tests-gate", "tests", "javascript-coverage"],
  ["tests-gate", "standalone-pr", "linux-api-tests"],
  ["tests-gate", "native-test-build", "changes"],
]) {
  test(`${name} allows only an intentional Rust skip (${allowed})`, () => {
    const skipped = { [allowed]: { result: "skipped" }, changes: { result: "success" } };
    assert.equal(gate(name, skipped, "false").status, 0);
    for (const required of ["true", ""]) assert.equal(gate(name, skipped, required).status, 1);
    for (const result of ["failure", "cancelled"])
      assert.equal(gate(name, { [allowed]: { result } }, "false").status, 1);
    assert.equal(gate(name, { [forbidden]: { result: "skipped" } }, "false").status, 1);
    assert.equal(gate(name, { changes: { result: "failure" } }, "false").status, 1);
  });
}
test("Rust validation uses the same path scope on every event and merges skip with their producers", () => {
  for (const scope of ["rust", "macos", "windows"]) {
    assert.equal(
      parse(workflow).jobs.changes.outputs[scope],
      "${{ steps.rust-paths.outputs.rust != 'false' }}",
    );
  }
  for (const name of ["quality-rust", "docs-tests"])
    assert.match(job(name), /if: \$\{\{ needs.changes.outputs.rust == 'true' \}\}/);
  assert.match(
    job("rust-coverage-build"),
    /if: \$\{\{ github\.event_name != 'merge_group' && needs\.changes\.outputs\.rust == 'true' \}\}/,
  );
  assert.match(
    job("rust-tests-merge-group"),
    /if: \$\{\{ github\.event_name == 'merge_group' && needs\.changes\.outputs\.rust == 'true' \}\}/,
  );
  assert.match(
    job("tests"),
    /^    if: \$\{\{ !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && github\.event_name != 'merge_group' && !cancelled\(\) && needs.changes.outputs.rust == 'true' \}\}$/m,
  );
  assert.match(workflow, /node --test[^\n]*rust-pr-scope.test.cjs/);
  assert.match(job("tests-gate"), /name: Tests with coverage\n/);
  assert.match(
    job("tests-gate"),
    /if: \$\{\{ !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && !cancelled\(\) \}\}/,
  );
  assert.match(job("ast-analysis"), /name: AST analysis\n/);
  assert.doesNotMatch(job("ast-analysis"), /^    if:/m);
});

test("the coverage gate requires the standalone job for the current event", () => {
  const results = Object.fromEntries(
    ["standalone-build", "standalone-shards", "standalone-pr"].map((id) => [
      id,
      { result: "success" },
    ]),
  );
  for (const [event, inactive] of [
    ["pull_request", ["standalone-build", "standalone-shards"]],
    ["push", ["standalone-pr"]],
    ["workflow_dispatch", ["standalone-pr"]],
  ]) {
    for (const name of Object.keys(results)) {
      const changed = { ...results, [name]: { result: "skipped" } };
      assert.equal(
        gate("tests-gate", changed, "true", event).status,
        inactive.includes(name) ? 0 : 1,
      );
    }
  }
});
