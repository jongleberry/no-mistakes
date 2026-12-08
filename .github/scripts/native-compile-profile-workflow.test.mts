import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { workflowJob } from "./workflow-contract.mts";
const source = readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8");

test("shared compilation profiling is an explicit cold experiment, without cache or artifact reuse", () => {
  assert.match(
    source,
    /profile_native_compile:\n        description:.*\n        type: boolean\n        default: false/,
  );
  const job = workflowJob(source, "native-compile-profile");
  assert.match(
    job,
    /if: \$\{\{ github.event_name == 'workflow_dispatch' && inputs.profile_native_compile \}\}/,
  );
  assert.match(job, /runs-on: macos-15/);
  assert.match(job, /timeout-minutes: 30/);
  assert.match(
    job,
    /name: Measure separate Cargo invocations with shared target artifacts\n        timeout-minutes: 25/,
  );
  assert.doesNotMatch(job, /NO_MISTAKES_BUILD_NAPI/);
  assert.match(job, /CARGO_BUILD_JOBS: "3"/);
  assert.match(job, /node \.github\/scripts\/native-compile-profile.mts/);
  assert.doesNotMatch(
    job,
    /rust-cache|actions\/cache|download-artifact|build-artifact-source|save-cache/,
  );
  assert.doesNotMatch(job, /actions: write|contents: write|pull-requests: write/);
  assert.match(job, /persist-credentials: false/);
  assert.match(job, /if: \$\{\{ always\(\) \}\}/);
  assert.match(job, /target\/native-compile-profile/);
  assert.match(job, /target\/native-build-diagnostics/);
  assert.match(job, /target\/native-test-build-diagnostics/);
});

test("profiling preserves normal native producers, tests, and required names", () => {
  for (const consumer of ["native-rust-tests-macos", "native-api-tests-macos"])
    assert.doesNotMatch(
      workflowJob(source, consumer),
      /profile_native_compile|native-compile-profile/,
    );
  assert.match(source, /name: Tests with coverage/);
  assert.match(source, /name: AST analysis/);
  assert.doesNotMatch(source, /--ignore-filename-regex/);
  const checks = workflowJob(source, "quality-source");
  assert.match(
    checks,
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
});
