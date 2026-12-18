import assert from "node:assert/strict";
import vitestConfig from "../../vitest.config.js";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";

const workflow = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml"));
const { jobs } = workflow;
const patch = jobs.tests;
const gate = jobs["tests-gate"];

test("the patch gate consumes the tested revision's coverage on pull request events only", () => {
  assert.match(patch.if, /github\.event_name == 'pull_request'/);
  assert.doesNotMatch(patch.if, /github\.event_name == 'merge_group'/);
  assert.equal(jobs["coverage-patch"], undefined);
  assert.doesNotMatch(patch.if, /needs\.(?!changes\.)/);
  const check = patch.steps.find((step) => step.name === "Require patch coverage inputs");
  const report = patch.steps.find((step) => step.name === "Write Rust coverage report");
  assert.ok(report && patch.steps.indexOf(report) < patch.steps.indexOf(check));
  assert.ok(
    patch.steps.indexOf(check) <
      patch.steps.findIndex((step) => step.name === "Download Linux CLI"),
  );
  assert.match(check.if, /docs-only != 'true'/);
  for (const [ready, expected] of [
    ["true", 0],
    ["false", 1],
    ["", 1],
  ]) {
    const result = spawnSync("bash", ["-e", "-c", check.run], {
      env: { INPUTS_READY: ready, SCRIPTS_LCOV_ARTIFACT_ID: "123" },
    });
    assert.equal(result.status, expected);
  }
  const inputs = check.env.INPUTS_READY;
  assert.match(inputs, /needs\.linux-runtime\.result == 'success'/);
  assert.match(inputs, /needs\.javascript-shards\.result == 'success'/);
  assert.match(
    inputs,
    /needs\.javascript-shards\.result == 'skipped' && needs\.changes\.outputs\.internal-rust == 'true'/,
  );
  const jsRequired = "needs.changes.outputs.internal-rust != 'true'";
  assert.ok(
    patch.steps
      .find((step) => step.name === "Download JavaScript LCOV shards")
      .if.includes(jsRequired),
  );
  assert.ok(patch.steps.at(-1).env.JAVASCRIPT_REQUIRED.includes(jsRequired));
  for (const [job, scope] of [
    ["native-rust-tests", "windows"],
    ["native-rust-tests-macos", "macos"],
    ["native-api-tests", "windows"],
    ["native-api-tests-macos", "macos"],
  ]) {
    const escaped = job.replace(/-/g, "\\-");
    assert.match(
      inputs,
      new RegExp(
        `needs\\.${escaped}\\.result == 'skipped' && needs\\.changes\\.outputs\\.${scope} == 'false'`,
      ),
    );
  }
  assert.deepEqual(patch.needs, [
    "changes",
    "rust-coverage-build",
    "rust-coverage-build-integration",
    "rust-coverage-shards",
    "rust-coverage-shards-integration",
    "linux-runtime",
    "quality-source",
    "javascript-shards",
    "native-rust-tests",
    "native-rust-tests-macos",
    "native-api-tests",
    "native-api-tests-macos",
  ]);
  assert.equal(patch.steps[0].with["fetch-depth"], 2);
  assert.equal(patch.steps[0].with["persist-credentials"], false);
  const artifacts = patch.steps.flatMap((step) => (step.with?.name ? [step.with.name] : []));
  for (const [job, name, downloadName] of [
    ["quality-source", "github-scripts-patch-lcov", "github-scripts-patch-lcov"],
    [
      "native-rust-tests",
      "native-rust-patch-lcov-${{ runner.os }}",
      "native-rust-patch-lcov-Windows",
    ],
    [
      "native-rust-tests-macos",
      "native-rust-patch-lcov-${{ runner.os }}",
      "native-rust-patch-lcov-macOS",
    ],
    ["native-api-tests", "native-api-patch-lcov-${{ runner.os }}", "native-api-patch-lcov-Windows"],
    [
      "native-api-tests-macos",
      "native-api-patch-lcov-${{ runner.os }}",
      "native-api-patch-lcov-macOS",
    ],
  ]) {
    assert.ok(artifacts.includes(downloadName), downloadName);
    const producer = jobs[job].steps.find((step) => step.with?.name === name);
    assert.ok(producer, `${job}: ${name}`);
    assert.match(producer.with.path, /lcov\.info/);
    if (job === "quality-source") {
      assert.match(expr(producer.if), /github\.event_name == 'pull_request'/);
    }
  }
  const jsDownload = patch.steps.find((step) => step.name === "Download JavaScript LCOV shards");
  assert.equal(jsDownload.with.pattern, "javascript-patch-lcov-*");
  assert.equal(jsDownload.with.path, ".coverage-patch/javascript");
  assert.equal(jsDownload.with["merge-multiple"], true);
  const jsProducer = jobs["javascript-shards"].steps.find(
    (step) => step.with?.name === "javascript-patch-lcov-${{ matrix.shard }}",
  );
  assert.ok(jsProducer, "javascript-shards: javascript-patch-lcov shard artifact");
  assert.equal(jsProducer.with.path, "coverage/lcov-${{ matrix.shard }}.info");
  assert.match(expr(jsProducer.if), /github\.event_name == 'pull_request'/);
  assert.equal(
    patch.steps.some((step) => step.name === "Collect JavaScript LCOV shards"),
    false,
  );
  const mergeScripts = jobs["quality-source"].steps.find(
    (step) => step.name === "Merge GitHub scripts LCOV",
  );
  assert.ok(mergeScripts, "quality-source must merge script LCOV parts");
  assert.match(expr(mergeScripts.if), /github\.event_name == 'pull_request'/);
  assert.match(mergeScripts.run, /node \.github\/scripts\/node-test-lcov\.mts merge/);
  assert.ok(!artifacts.includes("rust-patch-lcov"));
  assert.match(
    patch.steps.find((step) => step.name === "Use local Rust coverage reports").run,
    /target\/llvm-cov/,
  );
  const testsDirExport = jobs.tests.steps.find(
    (step) => step.name === "Require Rust tests-command patch coverage",
  );
  assert.match(report.run, /LLVM_COV=.*rust-export-split-lcov\.sh/);
  assert.ok(testsDirExport, "tests job must export crates/no-mistakes/src/tests patch LCOV");
  assert.match(testsDirExport.run, /target\/llvm-cov\/tests-dir\.lcov/);
  assert.doesNotMatch(testsDirExport.run, /--ignore-filename-regex/);
  for (const [job, stepName] of [
    ["native-rust-tests", "Export native Rust LCOV"],
    ["native-rust-tests-macos", "Export native Rust LCOV"],
    ["native-api-tests", "Export native API LCOV"],
    ["native-api-tests-macos", "Export native API LCOV"],
  ]) {
    const exporter = jobs[job].steps.find((step) => step.name === stepName);
    assert.ok(exporter, `${job}: ${stepName}`);
    assert.match(exporter.run, /node \.github\/scripts\/native-lcov\.mts/);
  }
  for (const [job, stepName, clearTarget] of [
    ["native-test-build", "Precompile native Rust test targets", null],
    ["native-rust-tests", "Run platform-specific Rust tests", "target/native-rust-cov"],
    ["native-rust-tests-macos", "Precompile native Rust test targets", null],
    ["native-rust-tests-macos", "Run platform-specific Rust tests", "target/native-rust-cov"],
    ["native-api-tests", "Run real N-API API test", "target/native-api-cov"],
    ["native-api-tests-macos", "Run real N-API API test", "target/native-api-cov"],
  ]) {
    const step = jobs[job].steps.find((candidate) => candidate.name === stepName);
    assert.ok(step, `${job}: ${stepName}`);
    assert.match(step.env.LLVM_PROFILE_FILE, /%p/);
    assert.match(step.env.LLVM_PROFILE_FILE, /%m/);
    assert.doesNotMatch(step.env.LLVM_PROFILE_FILE, /%9m/);
    if (clearTarget) {
      assert.equal(step.shell, "bash", `${job}: ${stepName}`);
      assert.match(step.run, new RegExp(`rm -rf ${clearTarget}\\b`), `${job}: ${stepName}`);
    }
  }
  assert.match(patch.steps.at(-1).env.RUST_TESTS_DIR_REQUIRED, /rust-coverage-core/);
  assert.equal(patch.steps.at(-1).env.SCRIPTS_COVERAGE_REQUIRED, "true");
  assert.match(patch.steps.at(-1).env.WINDOWS_REQUIRED, /outputs\.windows/);
  assert.match(patch.steps.at(-1).env.MACOS_REQUIRED, /outputs\.macos/);
  assert.equal(gate.name, "Tests with coverage");
  assert.ok(gate.needs.includes("tests"));
});

test("scripts LCOV publication controls patch inputs independently of source policy", (t) => {
  const source = jobs["quality-source"];
  const upload = source.steps.find((step) => step.id === "scripts-lcov-upload");
  assert.match(upload.uses, /^actions\/upload-artifact@[0-9a-f]{40}$/);
  assert.equal(upload.with.name, "github-scripts-patch-lcov");
  assert.equal(upload.with["if-no-files-found"], "error");
  assert.ok(!upload["continue-on-error"]);
  assert.equal(
    expr(source.outputs["scripts-lcov-artifact-id"]),
    "steps.scripts-lcov-upload.outputs.artifact-id",
  );
  const check = patch.steps.find((step) => step.name === "Require patch coverage inputs");
  assert.doesNotMatch(check.env.INPUTS_READY, /needs\.quality-source\./);
  assert.equal(
    expr(check.env.SCRIPTS_LCOV_ARTIFACT_ID),
    "needs.quality-source.outputs.scripts-lcov-artifact-id",
  );
  const download = patch.steps.find((step) => step.name === "Download GitHub scripts LCOV");
  assert.equal(download.with.name, upload.with.name);
  assert.ok(!download["continue-on-error"]);
  assert.match(patch.if, /!cancelled\(\)/);

  const fixture = path.join(import.meta.dirname, "fixtures/patch-coverage-source-policy.json");
  const scenarios = JSON.parse(fs.readFileSync(fixture, "utf8"));
  const qualityCheck = jobs.quality.steps.find(
    (step) => step.name === "Require all component jobs",
  );
  const results = scenarios.map(({ scenario, job }) => {
    const inputCheck = spawnSync("bash", ["-e", "-c", check.run], {
      encoding: "utf8",
      env: {
        INPUTS_READY: "true",
        SCRIPTS_LCOV_ARTIFACT_ID: job.outputs["scripts-lcov-artifact-id"] ?? "",
      },
    });
    const policyCheck = spawnSync("bash", ["-e", "-c", qualityCheck.run], {
      encoding: "utf8",
      env: { ...process.env, RESULTS: JSON.stringify({ "quality-source": job }) },
    });
    return {
      scenario,
      patchInputs: {
        status: inputCheck.status,
        stdout: inputCheck.stdout,
        stderr: inputCheck.stderr,
      },
      qualityGate: {
        status: policyCheck.status,
        stdout: policyCheck.stdout,
        stderr: policyCheck.stderr,
      },
    };
  });
  t.assert.fileSnapshot(results, fixture + ".snap", {
    serializers: [(value) => JSON.stringify(value, null, 2) + "\n"],
  });
});

test("Rust shard profile artifacts reflect the archive group for scoped PRs", () => {
  const shards = jobs["rust-coverage-shards"];
  const upload = shards.steps.find(
    (step) => step.name === "Retain profiles and execution diagnostics",
  );
  assert.match(shards.env.COVERAGE_GROUP, /rust-coverage-core/);
  assert.equal(
    upload.with.name,
    "rust-coverage-shard-${{ env.COVERAGE_GROUP == 'lib' && 'lib-' || '' }}${{ matrix.shard }}",
  );
});

test("single-archive Rust coverage exports LCOV from the restored object inventory", () => {
  const report = jobs.tests.steps.find((step) => step.name === "Write Rust coverage report");
  assert.match(report.run, /else\s+node \.github\/scripts\/export-tests-dir-lcov\.mts --scoped/);
  assert.match(report.run, /nextest-objects\.json target\/llvm-cov\/lcov\.info/);
});

test("CI runs the coverage tooling tests on the required source policy lane", () => {
  const sourceSteps = jobs["quality-source"].steps;
  const shardingTestStep = sourceSteps.find((step) => step.name === "Test Rust coverage sharding");
  const llvm = sourceSteps.find((step) => step.with?.components === "llvm-tools-preview");
  assert.ok(llvm && shardingTestStep);
  assert.ok(sourceSteps.indexOf(llvm) < sourceSteps.indexOf(shardingTestStep));
  assert.equal(llvm.if, shardingTestStep.if);
  assert.ok(jobs.quality.needs.includes("quality-source"));
  assert.ok(gate.needs.includes("quality"));
  assert.ok(!jobs["rust-coverage-build"].needs.includes("quality-source"));
  assert.ok(!jobs["rust-coverage-build"].steps.some((step) => step.name === shardingTestStep.name));
  assert.match(
    shardingTestStep.run,
    /^node \.github\/scripts\/node-test-lcov\.mts run [\w-]+ --suite rust-coverage -- '\.github\/scripts\/\*\*\/\*\.test\.mts'$/,
  );
  const scriptsStep = sourceSteps.find((step) => step.name === "Test GitHub scripts");
  assert.match(
    scriptsStep.run,
    /^node \.github\/scripts\/node-test-lcov\.mts run [\w-]+ -- '\.github\/scripts\/\*\*\/\*\.test\.mts'$/,
  );
});

test("coverage jobs avoid filename exclusions at export", () => {
  for (const [jobName, job] of Object.entries(jobs)) {
    for (const step of job.steps ?? []) {
      if (typeof step.run === "string") {
        assert.doesNotMatch(
          step.run,
          /--ignore-filename-regex/,
          `job ${jobName} step ${step.name ?? "<unnamed>"} must not use --ignore-filename-regex`,
        );
      }
    }
  }
});

test("a skipped patch check fails the required gate on pull requests", () => {
  for (const [patchRequired, result, expected] of [
    ["true", "success", 0],
    ["true", "failure", 1],
    ["true", "skipped", 1],
    ["false", "skipped", 0],
  ]) {
    const child = spawnSync(process.execPath, [path.join(import.meta.dirname, "tests-gate.mts")], {
      env: {
        ...process.env,
        PATCH_REQUIRED: patchRequired,
        RESULTS: JSON.stringify({ tests: { result } }),
      },
    });
    assert.equal(child.status, expected, child.stderr.toString());
  }
});

test("Windows-only modules stay in patch coverage and crap scope once native LCOV is merged", () => {
  const {
    rules: [rule, crapRule],
  } = readWorkflow(path.join(import.meta.dirname, "../coverage-patch.yml"));
  const scoped = (candidate, targetRule) =>
    targetRule.include.some((pattern) => path.posix.matchesGlob(candidate, pattern)) &&
    !targetRule.exclude.some((pattern) => path.posix.matchesGlob(candidate, pattern));
  for (const directory of [
    "crates/no-mistakes-invocation/src/invocation/child/process_tree",
    "crates/no-mistakes-invocation/src/invocation/deadline/output/stdio",
    "crates/no-mistakes-invocation/src/platform/fs",
  ]) {
    assert.equal(scoped(directory + "/windows.rs", rule), true, directory);
    assert.equal(scoped(directory + "/windows.rs", crapRule), true, directory);
    assert.equal(scoped(directory + ".rs", rule), true, directory);
  }
  assert.equal(rule.options.unanalyzable ?? "report", "report");
});

test("production src/tests files stay in patch scope while test directories stay excluded", () => {
  const {
    rules: [rule],
  } = readWorkflow(path.join(import.meta.dirname, "../coverage-patch.yml"));
  const scoped = (file) =>
    rule.include.some((pattern) => path.posix.matchesGlob(file, pattern)) &&
    !rule.exclude.some((pattern) => path.posix.matchesGlob(file, pattern));
  for (const production of [
    "crates/no-mistakes/src/tests/mod.rs",
    "crates/no-mistakes/src/tests/plan.rs",
    "crates/no-mistakes/src/tests/impact.rs",
    "crates/no-mistakes/src/tests/graph.rs",
    "crates/no-mistakes/src/tests/plan/generate.rs",
    "crates/no-mistakes/src/plan.rs",
    "crates/no-mistakes-napi/src/filesystem/tasks.rs",
  ]) {
    assert.equal(scoped(production), true, production);
  }
  for (const excluded of [
    "crates/no-mistakes/src/tests/why_tests.rs",
    "crates/no-mistakes/src/tests/args/tests.rs",
    "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
    "crates/no-mistakes/src/ci/tests/foo.rs",
    "crates/no-mistakes/src/codebase/rules/coverage_patch/tests/foo.rs",
    "crates/no-mistakes-napi/src/tests/check.rs",
    "crates/no-mistakes/src/tests.rs",
  ]) {
    assert.equal(scoped(excluded), false, excluded);
  }
});

test("GitHub production scripts stay in patch scope while test suites and fixtures stay excluded", () => {
  const {
    rules: [rule],
  } = readWorkflow(path.join(import.meta.dirname, "../coverage-patch.yml"));
  const scoped = (file) =>
    rule.include.some((pattern) => path.posix.matchesGlob(file, pattern)) &&
    !rule.exclude.some((pattern) => path.posix.matchesGlob(file, pattern));
  for (const production of [
    ".github/scripts/node-test-lcov.mts",
    ".github/scripts/rust-pr-scope.mts",
    ".github/scripts/export-tests-dir-lcov.mts",
  ]) {
    assert.equal(scoped(production), true, production);
  }
  for (const excluded of [
    ".github/scripts/node-test-lcov.test.mts",
    ".github/scripts/frontend-memory-accounting/install-wheels.test.mts",
    ".github/scripts/fixtures/workflow-contract/builtins-only.mts",
    ".github/scripts/fixtures/node-test-lcov/.github/scripts/sample.mts",
    ".github/scripts/fixtures/node-test-lcov/.github/scripts/sample.test.mts",
  ]) {
    assert.equal(scoped(excluded), false, excluded);
  }
});

test("JavaScript package source stays in patch scope while test and config exclusions match Vitest", () => {
  const {
    rules: [rule],
  } = readWorkflow(path.join(import.meta.dirname, "../coverage-patch.yml"));
  const { include, exclude } = vitestConfig.test.coverage;
  const jsGlobs = (patterns) =>
    patterns.filter(
      (pattern) => pattern.startsWith("packages/") || pattern.startsWith(".github/scripts/"),
    );
  assert.deepEqual(jsGlobs(rule.include), include);
  assert.deepEqual(jsGlobs(rule.exclude), exclude);
  const scoped = (file) =>
    rule.include.some((pattern) => path.posix.matchesGlob(file, pattern)) &&
    !rule.exclude.some((pattern) => path.posix.matchesGlob(file, pattern));
  for (const production of [
    "packages/no-mistakes/index.js",
    "packages/no-mistakes/index.mjs",
    "packages/no-mistakes/planning.js",
    "packages/no-mistakes/diagnostics.js",
    "packages/no-mistakes/scripts/stage-native.js",
    "packages/eslint-plugin-no-mistakes/src/index.js",
    "packages/no-mistakes/test-timeout-policy/plugin.mjs",
  ]) {
    assert.equal(scoped(production), true, production);
  }
  for (const excluded of [
    "packages/no-mistakes/scripts/api-tests/context.js",
    "packages/eslint-plugin-no-mistakes/bench/source-proof.mjs",
    "packages/no-mistakes/test-timeout-policy/plugin.test.mjs",
    "packages/no-mistakes/scripts/api.test.js",
    "packages/eslint-plugin-no-mistakes/test/helpers.mjs",
    "packages/no-mistakes/fixtures/sample.js",
    "packages/no-mistakes/scripts/check-policy-test-helpers.js",
    "packages/no-mistakes/scripts/fixture-relative-path.js",
    "packages/eslint-plugin-no-mistakes/vitest.config.js",
  ]) {
    assert.equal(scoped(excluded), false, excluded);
  }
});

const gateFixture = path.join(import.meta.dirname, "fixtures/coverage-patch-gate");
const gateScript = path.join(import.meta.dirname, "check-coverage-patch.sh");

function git(cwd, ...args) {
  const child = spawnSync("git", args, { cwd, encoding: "utf8" });
  assert.equal(child.status, 0, child.stderr);
  return child.stdout.trim();
}

function gateRepository() {
  const repo = fs.mkdtempSync(path.join(os.tmpdir(), "coverage-patch-gate-"));
  git(repo, "init", "-q", "-b", "main");
  git(repo, "config", "user.email", "ci@example.test");
  git(repo, "config", "user.name", "CI");
  fs.cpSync(path.join(gateFixture, "base"), repo, { recursive: true });
  git(repo, "add", ".");
  git(repo, "commit", "-q", "-m", "base");
  const base = git(repo, "rev-parse", "HEAD");
  git(repo, "checkout", "-q", "-b", "pr");
  fs.cpSync(path.join(gateFixture, "change"), repo, { recursive: true });
  git(repo, "mv", "crates/demo/src/mod_list.rs", "crates/demo/src/mod_renamed.rs");
  git(repo, "add", "-A");
  git(repo, "commit", "-q", "-m", "change");
  git(repo, "checkout", "-q", "-b", "merge", base);
  git(repo, "merge", "-q", "--no-ff", "-m", "merge", "pr");
  fs.mkdirSync(path.join(repo, ".coverage-patch/javascript"), { recursive: true });
  fs.mkdirSync(path.join(repo, ".coverage-patch/scripts"));
  fs.mkdirSync(path.join(repo, ".coverage-patch/rust"));
  fs.mkdirSync(path.join(repo, ".coverage-patch/native-windows/rust"), { recursive: true });
  fs.mkdirSync(path.join(repo, ".coverage-patch/native-windows/api"), { recursive: true });
  fs.mkdirSync(path.join(repo, ".coverage-patch/native-macos/rust"), { recursive: true });
  fs.mkdirSync(path.join(repo, ".coverage-patch/native-macos/api"), { recursive: true });
  fs.cpSync(path.join(gateFixture, "runtime"), path.join(repo, ".coverage-patch/runtime"), {
    recursive: true,
  });
  for (const shard of [1, 2]) {
    fs.copyFileSync(
      path.join(gateFixture, "reports/javascript.lcov"),
      path.join(repo, `.coverage-patch/javascript/lcov-${shard}.info`),
    );
  }
  fs.copyFileSync(
    path.join(gateFixture, "reports/scripts.lcov"),
    path.join(repo, ".coverage-patch/scripts/lcov.info"),
  );
  fs.copyFileSync(
    path.join(gateFixture, "reports/rust.lcov"),
    path.join(repo, ".coverage-patch/rust/lcov.info"),
  );
  fs.copyFileSync(
    path.join(gateFixture, "reports/tests-dir.lcov"),
    path.join(repo, ".coverage-patch/rust/tests-dir.lcov"),
  );
  for (const [src, dest] of [
    ["native-windows-rust.lcov", "native-windows/rust/lcov.info"],
    ["native-windows-api.lcov", "native-windows/api/lcov.info"],
    ["native-macos-rust.lcov", "native-macos/rust/lcov.info"],
    ["native-macos-api.lcov", "native-macos/api/lcov.info"],
  ]) {
    fs.copyFileSync(
      path.join(gateFixture, "reports", src),
      path.join(repo, ".coverage-patch", dest),
    );
  }
  return { repo, base };
}

function runGate(repo, env) {
  return spawnSync("bash", [gateScript], {
    cwd: repo,
    encoding: "utf8",
    env: {
      PATH: process.env.PATH,
      RUST_REQUIRED: "true",
      RUST_TESTS_DIR_REQUIRED: "true",
      SCRIPTS_COVERAGE_REQUIRED: "true",
      WINDOWS_REQUIRED: "true",
      MACOS_REQUIRED: "true",
      ...env,
    },
  });
}

test("the gate uses the tested PR's first parent and merges every required report", () => {
  const { repo, base } = gateRepository();
  const child = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(child.status, 0, child.stderr);
  assert.equal(git(repo, "rev-parse", "refs/no-mistakes/coverage-base"), base);
  const seen = fs.readFileSync(path.join(repo, ".coverage-patch/seen.lcov"), "utf8");
  assert.match(seen, /SF:\/repo\/web\.js/);
  assert.equal([...seen.matchAll(/^SF:\/repo\/web\.js$/gm)].length, 2);
  assert.match(seen, /SF:\.github\/scripts\/sample\.mts/);
  assert.match(seen, /SF:\/repo\/other\.rs/);
  assert.match(seen, /SF:\/repo\/crates\/no-mistakes\/src\/tests\/plan\.rs/);
  assert.match(seen, /SF:crates\/demo\/src\/unknown_simple\.rs/);
  assert.match(seen, /SF:crates\/demo\/src\/windows_api\.rs/);
  assert.match(seen, /SF:crates\/demo\/src\/macos_rust\.rs/);
  assert.match(seen, /SF:crates\/demo\/src\/macos_api\.rs/);
  assert.ok(seen.includes(`SF:${repo}/crates/demo/src/lib.rs\nend_of_record`));
  for (const empty of ["lib.rs", "mod_renamed.rs", "traits.rs", "types.rs"]) {
    assert.ok(seen.includes(`SF:${repo}/crates/demo/src/${empty}\nend_of_record`));
  }
  assert.equal(
    seen.includes(`SF:${repo}/crates/demo/src/unknown_simple.rs\nend_of_record`),
    false,
    "repo-relative native SF record must not get a duplicate empty record",
  );
  assert.ok(
    ["body.rs", "array_return.rs", "raw_ident.rs", "nested_array.rs"].every(
      (name) => !seen.includes(name),
    ),
    "a file with a function body gets no empty record",
  );
  const args = fs.readFileSync(path.join(repo, ".coverage-patch/cli-args.txt"), "utf8");
  assert.match(
    args,
    /check\n--root\n.*\n--config\n\.github\/coverage-patch\.yml\n--format\njson\n--profile\nci\n--timings\n--progress/,
  );
});

test("the gate script fails closed on missing input", () => {
  const { repo } = gateRepository();
  const unsupported = runGate(repo, { GITHUB_EVENT_NAME: "push" });
  assert.equal(unsupported.status, 2, unsupported.stderr);
  const queue = runGate(repo, { GITHUB_EVENT_NAME: "merge_group" });
  assert.equal(queue.status, 2, queue.stderr);
  const firstShard = path.join(repo, ".coverage-patch/javascript/lcov-1.info");
  const secondShard = path.join(repo, ".coverage-patch/javascript/lcov-2.info");
  fs.writeFileSync(firstShard, "");
  const emptyJavaScript = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(emptyJavaScript.status, 1, emptyJavaScript.stderr);
  assert.match(
    emptyJavaScript.stderr,
    /Missing or empty LCOV report: \.coverage-patch\/javascript\/lcov-1\.info/,
  );
  fs.copyFileSync(path.join(gateFixture, "reports/javascript.lcov"), firstShard);
  fs.rmSync(secondShard);
  const missingSecondShard = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(missingSecondShard.status, 1, missingSecondShard.stderr);
  assert.match(
    missingSecondShard.stderr,
    /Missing or empty LCOV report: \.coverage-patch\/javascript\/lcov-2\.info/,
  );
  fs.rmSync(firstShard);
  const missingJavaScript = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(missingJavaScript.status, 1, missingJavaScript.stderr);
  assert.match(
    missingJavaScript.stderr,
    /Missing or empty LCOV report: \.coverage-patch\/javascript\/lcov-1\.info/,
  );
  assert.equal(
    runGate(repo, { GITHUB_EVENT_NAME: "pull_request", JAVASCRIPT_REQUIRED: "false" }).status,
    0,
  );
  for (const file of [firstShard, secondShard]) {
    fs.copyFileSync(path.join(gateFixture, "reports/javascript.lcov"), file);
  }
  fs.writeFileSync(path.join(repo, ".coverage-patch/rust/lcov.info"), "");
  const empty = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(empty.status, 1, empty.stderr);
  assert.match(empty.stderr, /Missing or empty LCOV report: \.coverage-patch\/rust\/lcov\.info/);
  fs.copyFileSync(
    path.join(gateFixture, "reports/rust.lcov"),
    path.join(repo, ".coverage-patch/rust/lcov.info"),
  );
  fs.writeFileSync(path.join(repo, ".coverage-patch/rust/tests-dir.lcov"), "");
  const emptyTestsDir = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(emptyTestsDir.status, 1, emptyTestsDir.stderr);
  assert.match(
    emptyTestsDir.stderr,
    /Missing or empty LCOV report: \.coverage-patch\/rust\/tests-dir\.lcov/,
  );
  fs.copyFileSync(
    path.join(gateFixture, "reports/tests-dir.lcov"),
    path.join(repo, ".coverage-patch/rust/tests-dir.lcov"),
  );
  for (const [src, rel, toggle] of [
    ["native-windows-rust.lcov", "native-windows/rust/lcov.info", "WINDOWS_REQUIRED"],
    ["native-windows-api.lcov", "native-windows/api/lcov.info", "WINDOWS_REQUIRED"],
    ["native-macos-rust.lcov", "native-macos/rust/lcov.info", "MACOS_REQUIRED"],
    ["native-macos-api.lcov", "native-macos/api/lcov.info", "MACOS_REQUIRED"],
  ]) {
    const file = path.join(repo, ".coverage-patch", rel);
    fs.writeFileSync(file, "");
    const failed = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
    assert.equal(failed.status, 1, failed.stderr);
    assert.match(
      failed.stderr,
      new RegExp(`Missing or empty LCOV report: \\.coverage-patch/${rel.replace(/\./g, "\\.")}`),
    );
    assert.equal(runGate(repo, { GITHUB_EVENT_NAME: "pull_request", [toggle]: "false" }).status, 0);
    fs.copyFileSync(path.join(gateFixture, "reports", src), file);
  }
  const scoped = runGate(repo, {
    GITHUB_EVENT_NAME: "pull_request",
    RUST_TESTS_DIR_REQUIRED: "false",
  });
  assert.equal(scoped.status, 0, scoped.stderr);
  const optional = runGate(repo, {
    GITHUB_EVENT_NAME: "pull_request",
    RUST_REQUIRED: "false",
    WINDOWS_REQUIRED: "false",
    MACOS_REQUIRED: "false",
  });
  assert.equal(optional.status, 0, optional.stderr);

  fs.copyFileSync(
    path.join(gateFixture, "reports/tests-dir.lcov"),
    path.join(repo, ".coverage-patch/rust/tests-dir.lcov"),
  );
  fs.writeFileSync(path.join(repo, ".coverage-patch/scripts/lcov.info"), "");
  const emptyScripts = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(emptyScripts.status, 1, emptyScripts.stderr);
  assert.match(
    emptyScripts.stderr,
    /Missing or empty LCOV report: \.coverage-patch\/scripts\/lcov\.info/,
  );
  const optionalScripts = runGate(repo, {
    GITHUB_EVENT_NAME: "pull_request",
    SCRIPTS_COVERAGE_REQUIRED: "false",
  });
  assert.equal(optionalScripts.status, 0, optionalScripts.stderr);
});

const flat = (value) =>
  String(value)
    .replace(/^\$\{\{\s*|\s*\}\}$/g, "")
    .replace(/\s+/g, " ")
    .trim();
const expr = flat;
const release = readWorkflow(path.join(import.meta.dirname, "../workflows/release.yml"));
const read = (file) =>
  fs.readFileSync(path.join(import.meta.dirname, "../workflows", file), "utf8");

// docs/development/ci-builds.md: coverage is collected and checked on pull requests only.
test("Rust coverage shards, report, and complexity run on pull requests only", () => {
  for (const id of ["rust-coverage-shards", "rust-coverage-shards-integration"]) {
    assert.equal(expr(jobs[id].if), "github.event_name == 'pull_request'", id);
  }
  for (const id of ["tests", "rust-coverage-build-integration"]) {
    assert.match(expr(jobs[id].if), /^github\.event_name == 'pull_request' && /, id);
  }
  assert.equal(jobs["javascript-coverage"], undefined);
  assert.match(expr(jobs.tests.if), /github\.event_name == 'pull_request'/);
});

test("the instrumented build runs outside pull requests only to populate or measure caches", () => {
  const condition = expr(jobs["rust-coverage-build"].if);
  for (const allowed of [
    "github.event_name == 'push' && (github.ref == 'refs/heads/main' || github.ref == 'refs/heads/ci/cold-build' || startsWith(github.ref, 'refs/heads/ci/warm-build-'))",
    "github.event_name == 'workflow_dispatch' && inputs.seed_coverage_cache",
  ]) {
    assert.ok(condition.includes(allowed), allowed);
  }
  assert.doesNotMatch(condition, /merge_group/);
});

test("every non-pull-request event except a main push runs uninstrumented Rust tests", () => {
  const job = jobs["rust-tests-merge-group"];
  assert.equal(
    expr(job.if),
    "github.event_name != 'pull_request' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.rust == 'true'",
  );
  const run = job.steps.find(({ name }) => name === "Run Rust tests").run;
  assert.doesNotMatch(run, /llvm-cov|instrument/);
  for (const nativeJob of ["native-api-tests", "native-api-tests-macos"]) {
    const step = jobs[nativeJob].steps.find(
      ({ name }) => name === "Instrument N-API addon for coverage",
    );
    assert.ok(step, nativeJob);
    assert.match(step.run, /--features no-mistakes\/default/, nativeJob);
  }
});

test("release runs JavaScript tests without coverage", () => {
  const steps = Object.values(release.jobs).flatMap((job) => job.steps ?? []);
  const tests = steps.filter(({ run }) => /pnpm run test:ci\b/.test(run ?? ""));
  assert.ok(tests.length > 0);
  for (const step of tests) assert.match(step.run, /--coverage\.enabled=false/);
  for (const step of steps) assert.doesNotMatch(step.run ?? "", /llvm-cov/);
});

test("no other workflow collects coverage", () => {
  for (const file of ["consumer-check.yml", "hosted-check.yml", "benchmarks.yml", "release.yml"]) {
    assert.doesNotMatch(read(file), /llvm-cov|--coverage(?!\.enabled=false)|codecov/i, file);
  }
});

test("tests-gate skips Rust coverage only outside pull requests and the plain suite only on pull requests", () => {
  const script = path.resolve(import.meta.dirname, "tests-gate.mts");
  const run = (event, results) =>
    spawnSync(process.execPath, [script], {
      encoding: "utf8",
      env: {
        ...process.env,
        MACOS_EVENT: event,
        PATCH_REQUIRED: String(event === "pull_request"),
        RUST_REQUIRED: "true",
        MACOS_REQUIRED: "true",
        WINDOWS_REQUIRED: "true",
        RESULTS: JSON.stringify(results),
      },
    }).status;
  const pr = { tests: { result: "success" }, "rust-tests-merge-group": { result: "skipped" } };
  const other = { tests: { result: "skipped" }, "rust-tests-merge-group": { result: "success" } };
  assert.equal(run("pull_request", pr), 0);
  assert.equal(run("pull_request", { ...pr, tests: { result: "skipped" } }), 1);
  for (const event of ["merge_group", "workflow_dispatch", "push"]) {
    assert.equal(run(event, other), 0, event);
    assert.equal(
      run(event, { ...other, "rust-tests-merge-group": { result: "skipped" } }),
      1,
      event,
    );
  }
});

test("the shared report is mandatory on JS-only PRs and Rust-visible docs PRs", () => {
  for (const [docs, rust, expected] of [
    ["false", "false", 1],
    ["true", "true", 1],
    ["true", "false", 0],
  ]) {
    const result = spawnSync(process.execPath, [path.join(import.meta.dirname, "tests-gate.mts")], {
      env: {
        PATCH_REQUIRED: "true",
        MACOS_EVENT: "pull_request",
        DOCS_ONLY: docs,
        RUST_REQUIRED: rust,
        RESULTS: JSON.stringify({ tests: { result: "skipped" } }),
      },
    });
    assert.equal(result.status, expected);
  }
  const integration = jobs["rust-coverage-shards-integration"];
  assert.equal(integration.strategy.matrix.shard.length, Number(patch.env.INTEGRATION_SHARDS));
  assert.match(
    integration.steps.find((step) => step.name === "Run Rust tests for coverage").run,
    /"\$SHARD_INDEX" 4$/,
  );
  const lib = jobs["rust-coverage-shards"];
  const collection = patch.steps.find((step) => step.id === "rust-shard-collection");
  const run = lib.steps.find((step) => step.name === "Run Rust tests for coverage");
  assert.equal(expr(run.env.SHARD_TOTAL), "strategy.job-total");
  assert.match(
    lib.strategy.matrix.shard,
    /rust-coverage-core == 'true' && '\[1, 2, 3\]' \|\| '\[1, 2\]'/,
  );
  assert.match(collection.env.SHARD_TOTAL, /rust-coverage-core == 'true' && '3' \|\| '2'/);
  assert.match(run.run, /"\$SHARD_INDEX" "\$SHARD_TOTAL"$/);
  assert.match(
    collection.run,
    /collect target\/coverage-bundle target\/coverage-shards "\$SHARD_TOTAL"$/,
  );
});
