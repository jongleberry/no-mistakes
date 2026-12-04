const assert = require("node:assert/strict");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/ci.yml"));
const job = workflow.jobs["javascript-coverage"];
const step = (name) => job.steps.find((entry) => entry.name === name);

test("merge-queue JavaScript shards run without coverage or a blob report", () => {
  const shards = workflow.jobs["javascript-shards"];
  const plain = shards.steps.find((entry) => entry.name === "Run plain JavaScript tests");
  const covered = shards.steps.find((entry) => entry.name === "Run JavaScript tests");

  assert.equal(plain?.if, "${{ github.event_name == 'merge_group' }}");
  assert.equal(plain.run, "pnpm run test:ci --shard=${{ matrix.shard }}/2 --coverage.enabled=false");
  assert.equal(covered.if, "${{ github.event_name != 'merge_group' }}");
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
