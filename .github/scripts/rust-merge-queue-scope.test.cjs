// Locks the merge-queue Rust scope (issue #5697): a merge group runs the changed
// Cargo packages plus reverse dependencies, any shared input runs everything, and
// the scheduled backstop keeps the whole workspace covered. See docs/development/ci-builds.md.
const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { parse } = require("yaml");
const { triggersRust } = require("./rust-pr-scope.cjs");
const { selectRustCrates, formatScopeOutputs } = require("./rust-crate-scope.cjs");

const workflows = path.join(__dirname, "../workflows");
const ci = parse(readFileSync(path.join(workflows, "ci.yml"), "utf8"));
const backstop = parse(readFileSync(path.join(workflows, "rust-backstop.yml"), "utf8"));
const event = JSON.parse(
  readFileSync(path.join(__dirname, "fixtures/merge-group/checks-requested.json"), "utf8"),
);
const step = (job, name) => job.steps.find((candidate) => candidate.name === name);
const select = (...paths) =>
  selectRustCrates(
    paths.map((file) => ({ status: "M", path: file })),
    { triggersRust },
  );

test("the saved merge_group payload carries the base commit the workflow reads", () => {
  assert.match(event.merge_group.base_sha, /^[0-9a-f]{40}$/);
  const diffBase = step(ci.jobs.changes, "Resolve diff base");
  assert.equal(diffBase.env.MERGE_GROUP_BASE_SHA, "${{ github.event.merge_group.base_sha }}");
  assert.match(diffBase.run, /--merge-group-base "\$MERGE_GROUP_BASE_SHA"/);
  assert.equal(
    step(ci.jobs.changes, "Check Rust paths").env.BASE_SHA,
    "${{ steps.diff-base.outputs.rust-base-sha }}",
  );
  // Only the Rust scope narrows; the other path scopes keep the empty merge-group base.
  for (const name of ["Check timeout-policy browser paths", "Check docs-only paths"])
    assert.equal(
      step(ci.jobs.changes, name).env.BASE_SHA,
      "${{ steps.diff-base.outputs.base-sha }}",
    );
});

test("a merge group that changes one leaf crate selects it and its reverse dependencies only", () => {
  const selection = select("crates/no-mistakes-lockfile/src/lib.rs");
  assert.equal(selection.all, false);
  assert.ok(selection.selectedCrates.has("no-mistakes-lockfile"));
  assert.ok(selection.selectedCrates.has("no-mistakes"));
  assert.ok(!selection.selectedCrates.has("no-mistakes-postgres-sql"));
  const outputs = formatScopeOutputs(selection);
  assert.match(outputs, /^rust-coverage-packages=\[.*"no-mistakes-lockfile".*\]$/m);
});

for (const file of [
  "Cargo.lock",
  "Cargo.toml",
  "rust-toolchain.toml",
  ".cargo/config.toml",
  ".github/workflows/ci.yml",
  ".github/scripts/rust-crate-scope.cjs",
  ".github/actions/start-test-postgres/action.yml",
]) {
  test(`a merge group touching ${file} runs the whole workspace`, () => {
    const selection = select("crates/no-mistakes-lockfile/src/lib.rs", file);
    assert.equal(selection.rust, true);
    assert.equal(selection.all, true);
    assert.match(formatScopeOutputs(selection), /^rust-coverage-packages=null$/m);
  });
}

test("a merge group of independent inputs skips the Rust test jobs", () => {
  const selection = select("packages/eslint-plugin-no-mistakes/src/index.js", "README.md");
  assert.equal(selection.rust, false);
  assert.match(formatScopeOutputs(selection), /^rust=false$/m);
});

test("the merge-queue matrix runs the selected packages and tolerates empty partitions", () => {
  const run = step(ci.jobs["rust-tests-merge-group"], "Run Rust tests");
  assert.equal(run.env.COVERAGE_PACKAGES, "${{ needs.changes.outputs.rust-coverage-packages }}");
  assert.match(run.run, /rust-package-args\.cjs/);
  assert.match(run.run, /"\$\{package_args\[@\]\}"/);
  assert.doesNotMatch(run.run, /--workspace/);
  assert.match(run.run, /--no-tests pass/);
});

test("standalone library jobs narrow in the queue and the gate accepts exactly that skip", () => {
  assert.match(
    ci.jobs["standalone-build"].if,
    /github\.event_name != 'merge_group' \|\| needs\.changes\.outputs\.rust-standalone == 'true'/,
  );
  const gate = (results, env) =>
    spawnSync(process.execPath, [path.join(__dirname, "tests-gate.cjs")], {
      encoding: "utf8",
      env: {
        ...process.env,
        PATCH_REQUIRED: "false",
        RUST_REQUIRED: "true",
        MACOS_REQUIRED: "true",
        WINDOWS_REQUIRED: "true",
        MACOS_EVENT: "merge_group",
        RESULTS: JSON.stringify(results),
        ...env,
      },
    }).status;
  const skipped = {
    "standalone-build": { result: "skipped" },
    "standalone-shards": { result: "skipped" },
  };
  assert.equal(gate(skipped, { STANDALONE_REQUIRED: "false" }), 0);
  assert.equal(gate(skipped, { STANDALONE_REQUIRED: "true" }), 1);
  assert.equal(
    gate({ "standalone-build": { result: "failure" } }, { STANDALONE_REQUIRED: "false" }),
    1,
  );
});

test("the scheduled backstop runs the same partitions over the whole workspace", () => {
  assert.deepEqual(Object.keys(backstop.on).sort(), ["schedule", "workflow_dispatch"]);
  assert.equal(backstop.on.schedule.length, 1);
  assert.match(backstop.on.schedule[0].cron, /^\d+ \*\/[1-6] \* \* \*$/);
  assert.deepEqual(backstop.permissions, { contents: "read" });
  assert.equal(backstop.concurrency["cancel-in-progress"], false);
  const queue = ci.jobs["rust-tests-merge-group"];
  const full = backstop.jobs["rust-tests"];
  assert.deepEqual(full.strategy.matrix, queue.strategy.matrix);
  assert.equal(full["timeout-minutes"], queue["timeout-minutes"]);
  assert.deepEqual(
    full.steps.map(({ uses }) => uses).filter(Boolean),
    queue.steps.map(({ uses }) => uses).filter(Boolean),
  );
  const queueRun = step(queue, "Run Rust tests");
  const fullRun = step(full, "Run Rust tests");
  assert.match(fullRun.run, /cargo nextest run --locked --workspace --all-features/);
  assert.equal(fullRun.env.CARGO_BUILD_JOBS, queueRun.env.CARGO_BUILD_JOBS);
  for (const flag of [
    "--no-fail-fast",
    "--retries 0",
    "--no-tests pass",
    "--ignore-default-filter",
  ])
    assert.ok(fullRun.run.includes(flag), flag);
});
