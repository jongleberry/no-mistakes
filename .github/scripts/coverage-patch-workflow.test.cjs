const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/ci.yml"));
const { jobs } = workflow;
const patch = jobs["coverage-patch"];
const gate = jobs["tests-gate"];

test("the patch gate consumes the tested revision's coverage on pull request events only", () => {
  assert.match(patch.if, /github\.event_name == 'pull_request'/);
  assert.doesNotMatch(patch.if, /github\.event_name == 'merge_group'/);
  assert.match(
    patch.if,
    /needs\.tests\.result == 'skipped' && needs\.changes\.outputs\.rust == 'false'/,
  );
  assert.deepEqual(patch.needs, ["changes", "linux-runtime", "javascript-coverage", "tests"]);
  assert.equal(patch.steps[0].with["fetch-depth"], 2);
  assert.equal(patch.steps[0].with["persist-credentials"], false);
  const artifacts = patch.steps.flatMap((step) => (step.with?.name ? [step.with.name] : []));
  for (const [job, name] of [
    ["javascript-coverage", "javascript-patch-lcov"],
    ["tests", "rust-patch-lcov"],
  ]) {
    assert.ok(artifacts.includes(name));
    const producer = jobs[job].steps.find((step) => step.with?.name === name);
    assert.match(producer.with.path, /lcov\.info/);
  }
  const rustUpload = jobs.tests.steps.find((step) => step.with?.name === "rust-patch-lcov");
  assert.match(rustUpload.with.path, /target\/llvm-cov\/tests-dir\.lcov/);
  const testsDirExport = jobs.tests.steps.find(
    (step) => step.name === "Export Rust tests-command patch coverage",
  );
  assert.ok(testsDirExport, "tests job must export crates/no-mistakes/src/tests patch LCOV");
  assert.match(testsDirExport.run, /target\/llvm-cov\/tests-dir\.lcov/);
  assert.doesNotMatch(testsDirExport.run, /--ignore-filename-regex/);
  assert.match(patch.steps.at(-1).env.RUST_TESTS_DIR_REQUIRED, /rust-coverage-core/);
  assert.equal(gate.name, "Tests with coverage");
  assert.ok(gate.needs.includes("coverage-patch"));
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
  assert.match(report.run, /else\s+node \.github\/scripts\/export-tests-dir-lcov\.cjs --scoped/);
  assert.match(report.run, /nextest-objects\.json target\/llvm-cov\/lcov\.info/);
});

test("CI runs the coverage tooling tests on the required source policy lane", () => {
  const sourceSteps = jobs["quality-source"].steps;
  const shardingTestStep = sourceSteps.find(
    (step) => step.name === "Test Rust coverage sharding",
  );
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
    /^node --test\b[^\n]*\.github\/scripts\/export-tests-dir-lcov\.test\.cjs\b/,
  );
  assert.match(shardingTestStep.run, /\.github\/scripts\/rust-profile-pooling\.test\.cjs\b/);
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
    const child = spawnSync(process.execPath, [path.join(__dirname, "tests-gate.cjs")], {
      env: {
        ...process.env,
        PATCH_REQUIRED: patchRequired,
        RESULTS: JSON.stringify({ "coverage-patch": { result } }),
      },
    });
    assert.equal(child.status, expected, child.stderr.toString());
  }
});

test("Linux patch coverage skips Windows-only modules and still requires Linux LCOV", () => {
  const {
    rules: [rule],
  } = readWorkflow(path.join(__dirname, "../coverage-patch.yml"));
  const scoped = (file) =>
    rule.include.some((pattern) => path.posix.matchesGlob(file, pattern)) &&
    !rule.exclude.some((pattern) => path.posix.matchesGlob(file, pattern));
  for (const directory of [
    "crates/no-mistakes-invocation/src/invocation/child/process_tree",
    "crates/no-mistakes-invocation/src/invocation/deadline/output/stdio",
    "crates/no-mistakes-napi/src/filesystem",
  ]) {
    assert.equal(scoped(directory + "/windows.rs"), false, directory);
    assert.equal(scoped(directory + ".rs"), true, directory);
  }
  assert.equal(rule.options.unanalyzable ?? "report", "report");
});

test("production src/tests files stay in patch scope while test directories stay excluded", () => {
  const {
    rules: [rule],
  } = readWorkflow(path.join(__dirname, "../coverage-patch.yml"));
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
  ]) {
    assert.equal(scoped(production), true, production);
  }
  for (const excluded of [
    "crates/no-mistakes/src/tests/why_tests.rs",
    "crates/no-mistakes/src/tests/args/tests.rs",
    "crates/no-mistakes/src/tests/configured_plan/tests/changed_test_policy.rs",
    "crates/no-mistakes/src/tests/prepared_plan/cross_framework.rs",
    "crates/no-mistakes/src/ci/tests/foo.rs",
    "crates/no-mistakes/src/codebase/rules/coverage_patch/tests/foo.rs",
    "crates/no-mistakes-napi/src/tests/check.rs",
    "crates/no-mistakes/src/tests.rs",
    "crates/no-mistakes-napi/src/filesystem/tasks.rs",
  ]) {
    assert.equal(scoped(excluded), false, excluded);
  }
});

const gateFixture = path.join(__dirname, "fixtures/coverage-patch-gate");
const gateScript = path.join(__dirname, "check-coverage-patch.sh");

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
  fs.mkdirSync(path.join(repo, ".coverage-patch/rust"));
  fs.cpSync(path.join(gateFixture, "runtime"), path.join(repo, ".coverage-patch/runtime"), {
    recursive: true,
  });
  fs.copyFileSync(
    path.join(gateFixture, "reports/javascript.lcov"),
    path.join(repo, ".coverage-patch/javascript/lcov.info"),
  );
  fs.copyFileSync(
    path.join(gateFixture, "reports/rust.lcov"),
    path.join(repo, ".coverage-patch/rust/lcov.info"),
  );
  fs.copyFileSync(
    path.join(gateFixture, "reports/tests-dir.lcov"),
    path.join(repo, ".coverage-patch/rust/tests-dir.lcov"),
  );
  return { repo, base };
}

function runGate(repo, env) {
  return spawnSync("bash", [gateScript], {
    cwd: repo,
    encoding: "utf8",
    env: { PATH: process.env.PATH, RUST_REQUIRED: "true", RUST_TESTS_DIR_REQUIRED: "true", ...env },
  });
}

test("the gate uses the tested PR's first parent and merges every required report", () => {
  const { repo, base } = gateRepository();
  const child = runGate(repo, { GITHUB_EVENT_NAME: "pull_request" });
  assert.equal(child.status, 0, child.stderr);
  assert.equal(git(repo, "rev-parse", "refs/no-mistakes/coverage-base"), base);
  const seen = fs.readFileSync(path.join(repo, ".coverage-patch/seen.lcov"), "utf8");
  assert.match(seen, /SF:\/repo\/web\.js/);
  assert.match(seen, /SF:\/repo\/other\.rs/);
  assert.match(seen, /SF:\/repo\/crates\/no-mistakes\/src\/tests\/plan\.rs/);
  assert.ok(seen.includes(`SF:${repo}/crates/demo/src/lib.rs\nend_of_record`));
  for (const empty of ["lib.rs", "mod_renamed.rs", "traits.rs", "types.rs"]) {
    assert.ok(seen.includes(`SF:${repo}/crates/demo/src/${empty}\nend_of_record`));
  }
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
  const scoped = runGate(repo, {
    GITHUB_EVENT_NAME: "pull_request",
    RUST_TESTS_DIR_REQUIRED: "false",
  });
  assert.equal(scoped.status, 0, scoped.stderr);
  const optional = runGate(repo, { GITHUB_EVENT_NAME: "pull_request", RUST_REQUIRED: "false" });
  assert.equal(optional.status, 0, optional.stderr);
});
