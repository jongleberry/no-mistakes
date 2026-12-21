import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { parse } from "yaml";

const workflow = parse(readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8"));
const retryCondition = "${{ !cancelled() && steps.pnpm-setup.outcome == 'failure' }}";

function assertRetryPair(
  job,
  index,
  { id, firstName, condition, retryName, action, firstTimeout, retryTimeout, retryWithoutCache },
) {
  const [first, backoff, retry] = job.steps.slice(index, index + 3);
  assert.ok(first && backoff && retry, "retry sequence must contain three steps");
  assert.equal(first.name, firstName);
  assert.equal(first.id, id);
  assert.equal(first["timeout-minutes"], firstTimeout);
  assert.equal(first["continue-on-error"], true);
  assert.equal(backoff.if, condition);
  assert.equal(backoff["timeout-minutes"], 1);
  assert.equal(backoff.shell, "bash");
  assert.match(backoff.run, /echo[^\n]*attempt 2 of 2/i);
  assert.match(backoff.run, /sleep 5/);
  assert.equal(retry.name, retryName);
  assert.equal(retry.if, condition);
  assert.equal(retry["timeout-minutes"], retryTimeout);
  assert.equal(retry["continue-on-error"] ?? false, false);
  assert.equal(retry.uses, first.uses);
  if (retryWithoutCache) {
    assert.match(backoff.run, /rm -rf "\$HOME\/setup-pnpm\/store"/);
    assert.deepEqual(retry.with, {
      runtime: first.with.runtime,
      cache: false,
      install: false,
      "cache-dependency-path": ".github/pnpm-lockfile-cache-disabled",
    });
  } else {
    assert.deepEqual(retry.with, first.with);
  }
  assert.ok(first.uses?.startsWith(action));
  assert.ok(job.steps.indexOf(retry) > index);
  assert.equal(job["continue-on-error"] ?? false, false);
}

test("every pnpm Node setup in CI has a bounded, fatal-on-exhaustion retry", () => {
  let count = 0;
  const matrixOperatingSystems = new Set();
  for (const [jobName, job] of Object.entries(workflow.jobs)) {
    const steps = job.steps ?? [];
    const setupAttempts = steps.filter((step) => step.uses?.startsWith("pnpm/setup@"));
    if (setupAttempts.length > 0) {
      assert.equal(setupAttempts.length, 2, `${jobName} must have exactly two pnpm/setup attempts`);
      count += setupAttempts.length;
    }
    for (let index = 0; index < steps.length; index += 1) {
      if (!steps[index].uses?.startsWith("pnpm/setup@")) continue;
      for (const row of job.strategy?.matrix?.include ?? []) {
        if (row.os) matrixOperatingSystems.add(row.os.toLowerCase());
      }
      assertRetryPair(job, index, {
        id: "pnpm-setup",
        firstName: "Set up pnpm and Node.js (attempt 1 of 2)",
        condition: retryCondition,
        retryName: "Retry pnpm and Node.js setup",
        action: "pnpm/setup@",
        firstTimeout: 3,
        retryTimeout: 3,
        retryWithoutCache: true,
      });
      const setup = steps[index];
      assert.ok(setup.with?.runtime, `${jobName} must retain its Node runtime selection`);
      assert.equal(steps[index + 2].with.runtime, setup.with.runtime);
      assert.equal(steps[index + 2].with.cache, false);
      index += 2;
    }
  }
  assert.equal(count, 16, "CI must retain all pnpm/setup attempts across its job definitions");
  assert.ok(
    [...matrixOperatingSystems].some((os) => os.startsWith("windows")),
    "pnpm setup matrix must include Windows",
  );
  assert.ok(
    [...matrixOperatingSystems].some((os) => os.startsWith("macos")),
    "pnpm setup matrix must include macOS",
  );
});

test("PR coverage shards verify their own producer's bundle before starting PostgreSQL", () => {
  for (const suffix of ["", "-integration"]) {
    const producer = `rust-coverage-build${suffix}`;
    const build = workflow.jobs[producer];
    const upload = build.steps.find((step) => step.id === "upload");
    assert.ok(upload.uses.startsWith("actions/upload-artifact@"));
    assert.equal(upload.with.path, "target/coverage-bundle");
    const retry = build.steps.find((step) => step.id === "upload-retry");
    assert.equal(upload["continue-on-error"], true);
    assert.equal(upload["timeout-minutes"] + retry["timeout-minutes"], 5);
    assert.equal(
      retry.if,
      "${{ !cancelled() && steps.build-artifact-source.outputs.reuse != 'true' && steps.upload.outcome == 'failure' }}",
    );
    assert.equal(retry.uses, upload.uses);
    assert.deepEqual(retry.with, { ...upload.with, overwrite: true });
    assert.equal(retry["continue-on-error"], undefined);
    for (const key of ["artifact-id", "artifact-digest"]) {
      assert.equal(
        build.outputs[key],
        "${{ steps.upload-retry.outputs." + key + " || steps.upload.outputs." + key + " }}",
      );
    }

    const job = workflow.jobs[`rust-coverage-shards${suffix}`];
    assert.equal(job.if, "${{ github.event_name == 'pull_request' }}");
    const index = job.steps.findIndex((step) => step.name === "Download instrumented Rust tests");
    assert.deepEqual(job.steps[index], {
      name: "Download instrumented Rust tests",
      "timeout-minutes": 5,
      env: {
        GH_TOKEN: "${{ github.token }}",
        ARTIFACT_ID: `\${{ needs.${producer}.outputs.artifact-id }}`,
        ARTIFACT_DIGEST: `\${{ needs.${producer}.outputs.artifact-digest }}`,
        RUST_TEST_BUNDLE: "coverage",
      },
      run: "python3 .github/scripts/download-rust-test-bundle.py",
    });
    assert.equal(job.steps[index + 1].name, "Start isolated PostgreSQL for catalog fixtures");
    assert.equal(job.steps[index + 1].if, undefined);
  }
});
