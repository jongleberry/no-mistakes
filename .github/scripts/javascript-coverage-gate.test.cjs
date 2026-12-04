const assert = require("node:assert/strict");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const workflow = readWorkflow(path.join(__dirname, "../workflows/ci.yml"));
const job = workflow.jobs["javascript-coverage"];
const step = (name) => job.steps.find((entry) => entry.name === name);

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
