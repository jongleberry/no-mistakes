const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const YAML = require("yaml");
const ci = YAML.parse(readFileSync(path.resolve(__dirname, "../workflows/ci.yml"), "utf8"));

test("Tests with coverage waits directly for the coverage merge and the Linux API shards", () => {
  assert.equal(ci.jobs["javascript-tests"], undefined);
  assert.ok(ci.jobs["tests-gate"].needs.includes("javascript-coverage"));
  assert.ok(ci.jobs["tests-gate"].needs.includes("linux-api-tests"));
});

test("a Linux retention sweep follows the Linux producers before the native ones finish", () => {
  const sweep = ci.jobs["retain-caches-linux"];
  assert.deepEqual(sweep.needs, ["linux-runtime", "rust-coverage-build"]);
  assert.equal(sweep.uses, "./.github/workflows/cache-retention.yml");
  assert.equal(sweep.with.best_effort, true);
  assert.match(sweep.if, /github.event_name == 'push' && github.ref == 'refs\/heads\/main'/);
  assert.match(sweep.if, /contains\(needs\.\*\.result, 'success'\)/);
  assert.ok(!ci.jobs["tests-gate"].needs.includes("retain-caches-linux"));
});

test("one main-only retention job waits for the cache producers without gating tests", () => {
  const retain = ci.jobs["retain-caches"];
  assert.deepEqual(retain.needs, [
    "linux-runtime",
    "native-api-tests",
    "native-api-tests-macos",
    "native-test-build",
    "native-rust-tests-macos",
    "rust-coverage-build",
  ]);
  assert.match(retain.if, /github.event_name == 'push' && github.ref == 'refs\/heads\/main'/);
  assert.match(retain.if, /contains\(needs\.\*\.result, 'success'\)/);
  for (const producer of ["native-api-tests", "native-api-tests-macos", "native-rust-tests-macos"])
    assert.ok(retain.if.includes(`needs.${producer}.outputs.built == 'true'`));
  assert.equal(retain.uses, "./.github/workflows/cache-retention.yml");
  assert.equal(retain.with.best_effort, true);
  assert.deepEqual(
    Object.keys(ci.jobs).filter((id) => id.startsWith("retain-")),
    ["retain-caches-linux", "retain-caches"],
  );
  assert.ok(!ci.jobs["tests-gate"].needs.includes("retain-caches"));
});

test("Clippy jobs share check metadata while retaining separate lint invocations", () => {
  const rust = ci.jobs["quality-rust"];
  const cache = rust.steps.find(({ name }) => name === "Cache Rust quality artifacts");
  assert.equal(cache.with["env-vars"], "NM_CI_RUST_CACHE_PROFILE");
  assert.equal(
    cache.env.NM_CI_RUST_CACHE_PROFILE,
    "${{ startsWith(matrix.command, 'cargo clippy ') && 'clippy-check' || '' }}",
  );
  assert.equal(rust.needs, "changes");
});

test("the source policy job scans committed binaries before installing tooling", () => {
  const steps = ci.jobs["quality-source"].steps.map(({ name }) => name);
  assert.deepEqual(steps.slice(0, 2), ["Checkout", "Check committed binary files"]);
});

test("the standalone library jobs are gone and default features are checked by quality-rust", () => {
  for (const id of ["standalone-build", "standalone-shards", "standalone-pr"]) {
    assert.equal(ci.jobs[id], undefined, id);
    assert.ok(!ci.jobs["tests-gate"].needs.includes(id), id);
  }
  assert.ok(!JSON.stringify(ci).includes("standalone-lib"));
  assert.equal(ci.jobs.changes.outputs["rust-standalone"], undefined);
  assert.ok(!ci.jobs["retain-caches-linux"].needs.includes("standalone-build"));
  assert.ok(!ci.jobs["retain-caches"].needs.includes("standalone-build"));
  const clippy = ci.jobs["quality-rust"].strategy.matrix.include.find(
    ({ name }) => name === "default-feature Clippy",
  );
  assert.equal(clippy.command, "cargo clippy --locked -p no-mistakes --all-targets -- -D warnings");
});

test("the merge queue runs Test CI and main pushes keep running to refresh caches", () => {
  assert.deepEqual(ci.on.merge_group, { types: ["checks_requested"] });
  assert.equal(ci.on.schedule, undefined);
  assert.ok(ci.on.push.branches.includes("main"));
  assert.equal(ci.concurrency["cancel-in-progress"], "${{ github.event_name == 'pull_request' }}");
});

test("the merge-queue Rust matrix runs every partition before the required gate", () => {
  const rust = ci.jobs["rust-tests-merge-group"];
  assert.equal(rust.needs, "changes");
  assert.equal(rust.strategy["fail-fast"], false);
  assert.deepEqual(
    rust.strategy.matrix.include.map(({ group, flags, partition }) => [group, flags, partition]),
    [
      ["lib", "--lib", "1/4"],
      ["lib", "--lib", "2/4"],
      ["lib", "--lib", "3/4"],
      ["lib", "--lib", "4/4"],
      ["integration", "--bins --test '*'", "1/3"],
      ["integration", "--bins --test '*'", "2/3"],
      ["integration", "--bins --test '*'", "3/3"],
    ],
  );
  const runTests = rust.steps.find(({ name }) => name === "Run Rust tests");
  assert.equal(runTests.env.TEST_PARTITION, "${{ matrix.partition }}");
  assert.match(runTests.run, /target_flags=\(\$\{\{ matrix\.flags \}\}\)/);
  assert.match(runTests.run, /cargo nextest run .*"\$\{target_flags\[@\]\}"/);
  assert.match(runTests.run, /--partition "hash:\$TEST_PARTITION"/);
  assert.ok(ci.jobs["tests-gate"].needs.includes("rust-tests-merge-group"));
});
