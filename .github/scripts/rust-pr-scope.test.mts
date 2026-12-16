import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { execFileSync, spawnSync } from "node:child_process";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";
import {
  validationScope,
  nativeRequired,
  shadowRequired,
  rustRequired,
  triggersNative,
  triggersRust,
} from "./rust-pr-scope.mts";
const workflow = readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8");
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
  "package.json",
  "pnpm-lock.yaml",
  "pnpm-workspace.yaml",
  "vitest.config.js",
]) {
  test(`non-input skips Rust: ${file}`, () => assert.equal(triggersRust(file), false));
}
for (const file of [
  "crates/no-mistakes/src/lib.rs",
  "Cargo.toml",
  "Cargo.lock",
  "rust-toolchain.toml",
  ".cargo/config.toml",
  ".github/workflows/ci.yml",
  ".github/scripts/standalone-shards.cjs",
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
]) {
  test(`Rust input runs Rust: ${file}`, () => assert.equal(triggersRust(file), true));
}
test("the AST guard and the Rust readers share the selector's Markdown input folders", () => {
  const inputs = readFileSync(path.join(import.meta.dirname, "rust-markdown-inputs.txt"), "utf8")
    .trim()
    .split(/\r?\n/);
  const rule = parse(
    readFileSync(
      path.join(
        import.meta.dirname,
        "../../.ast-grep/rules/no-unscoped-repository-markdown-read.yml",
      ),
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
  const result = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "rust-pr-scope.mts")],
    {
      input,
      encoding: "utf8",
    },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(
    result.stdout,
    [
      "shadow=false",
      "rust=true",
      "rust-coverage-packages=null",
      "rust-lockfile=true",
      "rust-actions-rules=true",
      "rust-invocation=true",
      "rust-complexity=true",
      "rust-coverage=true",
      "rust-postgres=true",
      "rust-rule-kernel=true",
      "rust-queues-rules=true",
      "rust-testing-rules=true",
      "rust-playwright=true",
      "rust-impacted-checks=true",
      "rust-tsconfig-gate=true",
      "rust-workflow-topology=true",
      "rust-dynamodb=true",
      "rust-napi=true",
      "rust-ts-facts=true",
      "native=false",
      "",
    ].join("\n"),
  );
});

test("nativeRequired gates platform, N-API, packaging, and CI changes while non-platform Rust skips native", () => {
  assert.equal(nativeRequired([]), true);
  assert.equal(triggersNative("crates/no-mistakes/src/lib.rs"), false);
  assert.equal(triggersNative("crates/no-mistakes-invocation/src/lib.rs"), true);
  assert.equal(
    nativeRequired([
      { path: "crates/no-mistakes/src/lib.rs" },
      { path: "crates/no-mistakes-postgres-rules/src/lib.rs" },
    ]),
    false,
  );
  assert.equal(
    nativeRequired([
      { path: "crates/no-mistakes/src/lib.rs" },
      { path: "crates/no-mistakes-napi/src/lib.rs" },
    ]),
    true,
  );
  assert.equal(nativeRequired([{ path: ".github/workflows/native-build-timings.yml" }]), true);

  for (const file of [
    "crates/no-mistakes-postgres-rules/src/lib.rs",
    "crates/no-mistakes/src/lib.rs",
  ]) {
    const result = spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "rust-pr-scope.mts")],
      {
        input: `M\0${file}\0`,
        encoding: "utf8",
      },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /^rust=true$/m, file);
    assert.match(result.stdout, /^native=false$/m, file);
  }

  for (const file of [
    "crates/no-mistakes-invocation/src/lib.rs",
    "crates/no-mistakes-napi/src/lib.rs",
    "packages/no-mistakes/index.js",
    "Cargo.lock",
    "crates/no-mistakes/build.rs",
    ".github/workflows/ci.yml",
  ]) {
    const result = spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "rust-pr-scope.mts")],
      {
        input: `M\0${file}\0`,
        encoding: "utf8",
      },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /^rust=true$/m, file);
    assert.match(result.stdout, /^native=true$/m, file);
  }

  for (const [args, input] of [
    [["--all"], ""],
    [[], ""],
  ]) {
    const result = spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "rust-pr-scope.mts"), ...args],
      {
        input,
        encoding: "utf8",
      },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /^rust=true$/m);
    assert.match(result.stdout, /^native=true$/m);
  }
});
function gate(name, results, required, event = "pull_request") {
  const args =
    name === "tests-gate"
      ? [path.join(import.meta.dirname, "tests-gate.mts")]
      : ["-e", job(name).match(/node -e '([^']+)'/)[1]];
  return spawnSync(process.execPath, args, {
    encoding: "utf8",
    env: {
      ...process.env,
      RESULTS: JSON.stringify(results),
      RUST_REQUIRED: required,
      DOCS_ONLY: results.changes?.outputs?.["docs-only"] ?? "false",
      MACOS_REQUIRED: required,
      WINDOWS_REQUIRED: required,
      MACOS_EVENT: event,
    },
  });
}
for (const [name, allowed, forbidden] of [
  ["quality", "quality-rust", "quality-source"],
  ["tests-gate", "docs-tests", "javascript-coverage"],
  ["tests-gate", "crate-tests", "linux-api-tests"],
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
test("Rust validation scopes PR and merge group native jobs while pushes and dispatches keep full Rust scope", () => {
  const outputs = parse(workflow).jobs.changes.outputs;
  assert.equal(
    outputs.rust,
    "${{ steps.rust-paths.outputs.rust != 'false' && steps.rust-paths.outputs.docs-contracts != 'true' }}",
  );
  for (const scope of ["macos", "windows"]) {
    assert.equal(
      outputs[scope],
      "${{ ((github.event_name == 'pull_request' || github.event_name == 'merge_group') && steps.rust-paths.outputs.native != 'false') || ((github.event_name == 'push' || github.event_name == 'workflow_dispatch') && steps.rust-paths.outputs.rust != 'false') }}",
      scope,
    );
  }
  const skippedNativePr = {
    changes: { result: "success" },
    tests: { result: "success" },
    "native-test-build": { result: "skipped" },
    "native-rust-tests": { result: "skipped" },
    "native-rust-tests-macos": { result: "skipped" },
    "native-api-tests": { result: "skipped" },
    "native-api-tests-macos": { result: "skipped" },
  };
  for (const event of ["pull_request", "merge_group"])
    assert.equal(
      spawnSync(process.execPath, [path.join(import.meta.dirname, "tests-gate.mts")], {
        encoding: "utf8",
        env: {
          ...process.env,
          RESULTS: JSON.stringify(skippedNativePr),
          RUST_REQUIRED: "true",
          MACOS_REQUIRED: "false",
          WINDOWS_REQUIRED: "false",
          MACOS_EVENT: event,
        },
      }).status,
      0,
    );
  assert.match(job("quality-rust"), /outputs.rust-source == 'true'/);
  assert.match(job("docs-tests"), /outputs.docs-contracts == 'true'/);
  assert.match(
    job("rust-coverage-build"),
    /if: >-\n\s+\$\{\{ needs\.changes\.outputs\.rust == 'true' &&/,
  );
  assert.match(
    job("rust-tests-merge-group"),
    /if: \$\{\{ github\.event_name != 'pull_request' && !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && needs\.changes\.outputs\.rust == 'true' \}\}/,
  );
  assert.match(job("tests"), /github.event_name == 'pull_request'/);
  assert.match(
    workflow,
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
  assert.match(job("tests-gate"), /name: Tests with coverage\n/);
  assert.match(
    job("tests-gate"),
    /if: \$\{\{ !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && !cancelled\(\) \}\}/,
  );
  assert.match(job("ast-analysis"), /name: AST analysis\n/);
  assert.match(
    job("ast-analysis"),
    /needs\.linux-runtime\.result == 'skipped' && needs\.changes\.outputs\.docs-only == 'true'/,
  );
});

test("the coverage gate treats a leftover standalone job result as a failure", () => {
  const results = { "standalone-pr": { result: "skipped" } };
  for (const event of ["pull_request", "push", "workflow_dispatch"])
    assert.equal(gate("tests-gate", results, "true", event).status, 1, event);
});

test("shadow planning runs for JS, TS, package changes and unknown scope", () => {
  for (const file of ["index.js", "app.tsx", "x.mts", "x.cjs", "packages/example/README.md"])
    assert.equal(shadowRequired([{ path: file }]), true);
  assert.equal(shadowRequired([]), true);
  assert.equal(shadowRequired([{ path: "src/lib.rs" }]), false);
  assert.match(job("shadow-test-plan"), /outputs.shadow == 'true'/);
});

test("docs contracts replace coverage only for Rust-visible docs on PRs", () => {
  const scope = (...paths) => validationScope(paths.map((path) => ({ path })));
  const doc = "docs/rules/test-no-duplicate-bodies.md";
  assert.deepEqual(scope(doc, "README.md"), { source: false, contracts: true });
  assert.deepEqual(scope(doc, "crates/no-mistakes/src/lib.rs"), { source: true, contracts: false });
  assert.deepEqual(scope(doc, ".github/workflows/ci.yml"), { source: true, contracts: false });
  const references = "plugins/no-mistakes/skills/no-mistakes/references";
  const page = "docs/node-api/getting-started.md";
  assert.deepEqual(scope(page, `${references}/${page}`), { source: false, contracts: true });
  assert.equal(scope(`${references}/rules/query-reached-per-item.md`).contracts, false);
  for (const other of [
    "docs/graph-edges.md",
    `${references}/docs/cli/check.md`,
    `${references}/docs/cli/diagnostics.md`,
    `${references}/docs/cli/unknown.md`,
    `${references}/rules/test-no-retries.md`,
    "plugins/no-mistakes/skills/no-mistakes/SKILL.md",
  ]) {
    assert.equal(scope(page, other).contracts, false, other);
  }
  assert.deepEqual(scope(), { source: true, contracts: false });
  const jobs = parse(workflow).jobs;
  assert.equal(
    jobs.changes.steps.find((step) => step.id === "rust-paths").env.PR_VALIDATION,
    "${{ github.event_name == 'pull_request' }}",
  );
  assert.match(job("docs-tests"), /--test suite_contracts -E 'test\(\/\^docs_\/\)'/);
  const results = {
    changes: { result: "success", outputs: { "docs-contracts": "true", "docs-only": "true" } },
    tests: { result: "skipped" },
    "docs-tests": { result: "success" },
  };
  assert.equal(gate("tests-gate", results, "false").status, 0);
  results["docs-tests"].result = "skipped";
  assert.equal(gate("tests-gate", results, "false").status, 1);
});

function assertFullRustScope(input, searchPath, warning) {
  const result = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "rust-pr-scope.mts")],
    {
      input,
      env: { ...process.env, PR_VALIDATION: "true", PATH: searchPath },
      encoding: "utf8",
    },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stderr, warning);
  assert.match(result.stdout, /^rust=true\nrust-coverage-packages=null$/m);
  assert.doesNotMatch(
    result.stdout,
    /^(rust-source|docs-contracts|internal-rust)=|^rust-.*=false$/m,
  );
}

test("PR docs keep full Rust validation when the workspace graph is unavailable", () => {
  assertFullRustScope("M\0docs/rules/test-no-duplicate-bodies.md\0", "", /selecting all crates/);
});

test("PR docs keep full Rust validation if only the later owner lookup fails", (t) => {
  const bin = mkdtempSync(path.join(tmpdir(), "scope-python-only-"));
  t.after(() => rmSync(bin, { recursive: true, force: true }));
  const python = execFileSync("python3", ["-c", "import sys; print(sys.executable)"], {
    encoding: "utf8",
  });
  symlinkSync(python.trim(), path.join(bin, "python3"));
  // Cargo.toml selects all crates without ast-grep. The docs lookup still needs it.
  assertFullRustScope(
    "M\0docs/graph-edges.md\0M\0Cargo.toml\0",
    bin,
    /Could not resolve Rust path owners; selecting all crates/,
  );
});

test("only PR scope emits the docs contract override", () => {
  const args = [path.join(import.meta.dirname, "rust-pr-scope.mts")];
  for (const value of ["true", "false"]) {
    const result = spawnSync(process.execPath, args, {
      input: "M\0docs/rules/test-no-duplicate-bodies.md\0",
      env: { ...process.env, PR_VALIDATION: value },
      encoding: "utf8",
    });
    assert.equal(result.status, 0, result.stderr);
    assert.match(result.stdout, /^rust=true$/m);
    if (value === "true") {
      assert.match(result.stdout, /^rust-source=false\ndocs-contracts=true\n/m);
    } else {
      assert.doesNotMatch(result.stdout, /^(rust-source|docs-contracts)=/m);
    }
  }
});
