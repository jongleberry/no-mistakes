const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/ci.yml"));
const { jobs } = workflow;
const patch = jobs["coverage-patch"];
const gate = jobs["tests-gate"];

test("the patch gate consumes the tested revision's coverage on PR and merge queue events", () => {
  assert.match(patch.if, /github\.event_name == 'pull_request'/);
  assert.match(patch.if, /github\.event_name == 'merge_group'/);
  assert.match(
    patch.if,
    /needs\.tests\.result == 'skipped' && needs\.changes\.outputs\.rust == 'false'/,
  );
  assert.deepEqual(patch.needs, ["changes", "linux-runtime", "javascript-coverage", "tests"]);
  assert.equal(patch.steps[0].with["fetch-depth"], 0);
  assert.equal(patch.steps[0].with["persist-credentials"], false);
  const artifacts = patch.steps.flatMap((step) => (step.with?.name ? [step.with.name] : []));
  for (const [job, name] of [
    ["javascript-coverage", "javascript-patch-lcov"],
    ["tests", "rust-quality-diagnostics"],
  ]) {
    assert.ok(artifacts.includes(name));
    const producer = jobs[job].steps.find((step) => step.with?.name === name);
    assert.match(producer.with.path, /lcov\.info/);
  }
  assert.equal(patch.steps.at(-1).env.MERGE_GROUP_BASE, "${{ github.event.merge_group.base_sha }}");
  assert.equal(gate.name, "Tests with coverage");
  assert.ok(gate.needs.includes("coverage-patch"));
});

test("a skipped patch check fails the required gate for PRs and merge groups", () => {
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
