const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { resolve } = require("node:path");
const { test } = require("node:test");
const { addedEntries, readEntries } = require("./test-correspondence-baseline.cjs");
const { readWorkflow } = require("./workflow-contract.cjs");

const fixture = resolve(__dirname, "../../test-cases/rules/test-correspondence/baseline");
const load = (file) => readEntries(readFileSync(resolve(fixture, file), "utf8"));

test("test correspondence baseline permits deleting resolved findings", () => {
  assert.deepEqual(addedEntries(load("resolved.json"), load("existing.json")), []);
});

test("test correspondence baseline rejects new and duplicated entries", () => {
  const existing = load("existing.json");
  const expanded = load("expanded.json");
  assert.deepEqual(addedEntries(expanded, existing), expanded.slice(1));
});

test("AST analysis compares the correspondence baseline to the PR and merge group base", () => {
  const workflow = readWorkflow(resolve(__dirname, "../workflows/ci.yml"));
  const step = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Verify test correspondence baseline",
  );
  assert.ok(step);
  assert.match(step.env.BASE_SHA, /github\.event\.pull_request\.base\.sha/);
  assert.match(step.env.BASE_SHA, /github\.event\.merge_group\.base_sha/);
  assert.match(step.run, /node \.github\/scripts\/test-correspondence-baseline\.cjs "\$BASE_SHA"/);
});
