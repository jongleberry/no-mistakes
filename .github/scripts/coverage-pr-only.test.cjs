const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const YAML = require("yaml");

const read = (file) => readFileSync(path.resolve(__dirname, "../workflows", file), "utf8");
const ci = YAML.parse(read("ci.yml"));
const release = YAML.parse(read("release.yml"));
const expr = (value) =>
  String(value)
    .replace(/^\$\{\{\s*|\s*\}\}$/g, "")
    .replace(/\s+/g, " ")
    .trim();

// docs/development/ci-builds.md: coverage is collected and checked on pull requests only.
test("Rust coverage shards, report, and complexity run on pull requests only", () => {
  for (const id of ["rust-coverage-shards", "rust-coverage-shards-integration"]) {
    assert.equal(expr(ci.jobs[id].if), "github.event_name == 'pull_request'", id);
  }
  for (const id of ["tests", "rust-coverage-build-integration", "javascript-coverage"]) {
    assert.match(expr(ci.jobs[id].if), /^github\.event_name == 'pull_request' && /, id);
  }
  assert.match(expr(ci.jobs["coverage-patch"].if), /github\.event_name == 'pull_request'/);
});

test("the instrumented build runs outside pull requests only to populate or measure caches", () => {
  const condition = expr(ci.jobs["rust-coverage-build"].if);
  for (const allowed of [
    "github.ref == 'refs/heads/main'",
    "github.ref == 'refs/heads/ci/cold-build'",
    "startsWith(github.ref, 'refs/heads/ci/warm-build-')",
    "github.event_name == 'workflow_dispatch' && inputs.seed_coverage_cache",
  ]) {
    assert.ok(condition.includes(allowed), allowed);
  }
  assert.doesNotMatch(condition, /merge_group/);
});

test("every non-pull-request event except a main push runs uninstrumented Rust tests", () => {
  const job = ci.jobs["rust-tests-merge-group"];
  assert.equal(
    expr(job.if),
    "github.event_name != 'pull_request' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.rust == 'true'",
  );
  const run = job.steps.find(({ name }) => name === "Run Rust tests").run;
  assert.doesNotMatch(run, /llvm-cov|instrument/);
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
  const script = path.resolve(__dirname, "tests-gate.cjs");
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
