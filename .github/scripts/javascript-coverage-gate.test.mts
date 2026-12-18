import assert from "node:assert/strict";
import vitestConfig from "../../vitest.config.js";
import path from "node:path";
import { test } from "node:test";
import { readWorkflow } from "./workflow-contract.mts";

const workflow = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml"));
const job = workflow.jobs["javascript-shards"];
const step = (name) => job.steps.find((entry) => entry.name === name);

test("only pull-request JavaScript shards collect and upload coverage", () => {
  assert.equal(
    job.if,
    "${{ !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.docs-only != 'true' && needs.changes.outputs.internal-rust != 'true' }}",
  );
  const upload = step("Upload JavaScript LCOV shard");
  assert.equal(upload.if, "${{ always() && github.event_name == 'pull_request' }}");
});

test("non-PR JavaScript shards run without coverage and PR shards report directly", () => {
  const plain = step("Run plain JavaScript tests");
  const covered = step("Run JavaScript tests");

  assert.equal(plain?.if, "${{ github.event_name != 'pull_request' }}");
  assert.equal(
    plain.run,
    "pnpm run test:ci --shard=${{ matrix.shard }}/2 --coverage.enabled=false",
  );
  assert.equal(covered.if, "${{ github.event_name == 'pull_request' }}");
  assert.equal(covered.run, "pnpm run test:ci --shard=${{ matrix.shard }}/2");
  assert.doesNotMatch(covered.run, /--reporter=blob\b/);
});

test("JavaScript patch LCOV shard export and shard failures remain fatal", () => {
  assert.equal(vitestConfig.test.coverage.thresholds, undefined);
  const upload = step("Upload JavaScript LCOV shard");
  assert.equal(upload["continue-on-error"] ?? false, false);
  assert.equal(upload.with.name, "javascript-patch-lcov-${{ matrix.shard }}");
  assert.equal(upload.with.path, "coverage/lcov-${{ matrix.shard }}.info");
  assert.equal(upload.with["if-no-files-found"], "error");
  const inputs = workflow.jobs.tests.steps.find(
    (entry) => entry.name === "Require patch coverage inputs",
  );
  assert.match(inputs.env.INPUTS_READY, /needs\.javascript-shards\.result == 'success'/);
  const download = workflow.jobs.tests.steps.find(
    (entry) => entry.name === "Download JavaScript LCOV shards",
  );
  assert.equal(download.with["merge-multiple"], true);
  const scriptsStep = workflow.jobs["quality-source"].steps.find(
    (entry) => entry.name === "Test GitHub scripts",
  );
  assert.match(
    scriptsStep.run,
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
});

test("Vitest coverage include and exclude match the patch gate package scope", () => {
  const {
    rules: [coveragePatch, crap],
  } = readWorkflow(path.join(import.meta.dirname, "../coverage-patch.yml"));
  const { include, exclude } = vitestConfig.test.coverage;
  const jsGlobs = (patterns) =>
    patterns.filter(
      (pattern) => pattern.startsWith("packages/") || pattern.startsWith(".github/scripts/"),
    );

  assert.equal(coveragePatch.rule, "coverage-patch");
  assert.equal(crap.rule, "crap");
  assert.deepEqual(include, jsGlobs(coveragePatch.include));
  assert.deepEqual(exclude, jsGlobs(coveragePatch.exclude));
  assert.deepEqual(include, jsGlobs(crap.include));
  assert.deepEqual(exclude, jsGlobs(crap.exclude));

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
