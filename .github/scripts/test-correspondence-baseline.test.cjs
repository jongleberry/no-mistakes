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

test("AST analysis compares the correspondence baseline to the PR, merge group, or previous successful push base", () => {
  const workflow = readWorkflow(resolve(__dirname, "../workflows/ci.yml"));
  const step = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Verify test correspondence baseline",
  );
  assert.ok(step);
  assert.match(step.env.BASE_SHA, /github\.event\.pull_request\.base\.sha/);
  assert.match(step.env.BASE_SHA, /github\.event\.merge_group\.base_sha/);
  assert.match(step.env.BASE_SHA, /steps\.fixture-baseline\.outputs\.base-sha/);
  const resolver = workflow.jobs["ast-analysis"].steps.find(
    ({ id }) => id === "fixture-baseline",
  );
  assert.match(resolver.run, /push-diff-base\.cjs/);
  assert.match(resolver.run, /printf 'base-sha=%s\\n' "\$BASE_SHA" >> "\$GITHUB_OUTPUT"/);
  assert.match(step.run, /node \.github\/scripts\/test-correspondence-baseline\.cjs "\$BASE_SHA"/);
});

test("the repository correspondence check has an explicit deadline within its CI step budget", () => {
  const workflow = readWorkflow(resolve(__dirname, "../workflows/ci.yml"));
  const check = workflow.jobs["ast-analysis"].steps.find(
    ({ name }) => name === "Run no-mistakes check",
  );
  assert.ok(check);
  const deadline = Number(check.run.match(/--timeout (\d+)/)?.[1]);
  assert.ok(deadline > 30);
  assert.ok(deadline < check["timeout-minutes"] * 60);
});
