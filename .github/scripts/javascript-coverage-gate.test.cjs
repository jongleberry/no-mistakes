const assert = require("node:assert/strict");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/ci.yml"));
const job = workflow.jobs["javascript-coverage"];
const step = (name) => job.steps.find((entry) => entry.name === name);

test("only pull-request JavaScript shards collect coverage and the merge job is pull-request only", () => {
  assert.equal(
    job.if,
    "${{ github.event_name == 'pull_request' && !cancelled() && needs.changes.outputs.docs-only != 'true' }}",
  );
  const upload = workflow.jobs["javascript-shards"].steps.find(
    (entry) => entry.name === "Upload JavaScript shard report",
  );
  assert.equal(upload.if, "${{ always() && github.event_name == 'pull_request' }}");
});

test("non-PR JavaScript shards run without coverage or a blob report", () => {
  const shards = workflow.jobs["javascript-shards"];
  const plain = shards.steps.find((entry) => entry.name === "Run plain JavaScript tests");
  const covered = shards.steps.find((entry) => entry.name === "Run JavaScript tests");

  assert.equal(plain?.if, "${{ github.event_name != 'pull_request' }}");
  assert.equal(
    plain.run,
    "pnpm run test:ci --shard=${{ matrix.shard }}/2 --coverage.enabled=false",
  );
  assert.equal(covered.if, "${{ github.event_name == 'pull_request' }}");
  assert.match(covered.run, /--reporter=blob\b/);
});

test("JavaScript patch LCOV export and shard failures remain fatal", () => {
  assert.equal(require("../../vitest.config.js").test.coverage.thresholds, undefined);
  const merge = step("Write merged JavaScript LCOV");
  const shards = step("Require all JavaScript shards");
  assert.match(merge.run, /--merge-reports --coverage/);
  assert.equal(merge["continue-on-error"] ?? false, false);
  assert.equal(shards["continue-on-error"] ?? false, false);
  assert.equal(shards.if, "${{ always() }}");
  assert.equal(shards.run, 'test "$SHARDS" = success');
  const patch = step("Upload JavaScript LCOV for the patch gate");
  assert.equal(patch["continue-on-error"] ?? false, false);
  const contracts = workflow.jobs["quality-source"].steps.find(
    (entry) => entry.name === "Test parallel CI contracts",
  );
  assert.ok(contracts.run.includes(".github/scripts/javascript-coverage-gate.test.cjs"));
});

test("Vitest coverage include and exclude match the patch gate package scope", () => {
  const {
    rules: [coveragePatch, crap],
  } = readWorkflow(path.join(__dirname, "../coverage-patch.yml"));
  const { include, exclude } = require("../../vitest.config.js").test.coverage;
  const packageGlobs = (patterns) => patterns.filter((pattern) => pattern.startsWith("packages/"));

  assert.equal(coveragePatch.rule, "coverage-patch");
  assert.equal(crap.rule, "crap");
  assert.deepEqual(include, packageGlobs(coveragePatch.include));
  assert.deepEqual(exclude, packageGlobs(coveragePatch.exclude));
  assert.deepEqual(include, packageGlobs(crap.include));
  assert.deepEqual(exclude, packageGlobs(crap.exclude));

  const scoped = (file) =>
    include.some((pattern) => path.posix.matchesGlob(file, pattern)) &&
    !exclude.some((pattern) => path.posix.matchesGlob(file, pattern));

  for (const measured of [
    "packages/no-mistakes/index.js",
    "packages/no-mistakes/index.mjs",
    "packages/no-mistakes/planning.js",
    "packages/no-mistakes/diagnostics.js",
    "packages/no-mistakes/scripts/stage-native.js",
    "packages/no-mistakes/workflow-topology-index.js",
    "packages/eslint-plugin-no-mistakes/src/index.js",
    "packages/no-mistakes/test-timeout-policy/plugin.mjs",
  ]) {
    assert.equal(scoped(measured), true, measured);
  }
  for (const ignored of [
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
    assert.equal(scoped(ignored), false, ignored);
  }
});
