import { readWorkflow, workflowJob as readWorkflowJob } from "./workflow-contract.mts";
import assert from "node:assert/strict";
import deadlinesJson from "./fixtures/rust-build-deadlines.json" with { type: "json" };
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";

const root = path.resolve(import.meta.dirname, "../..");
const workflowJob = (name) => {
  const workflow = readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8");
  return readWorkflowJob(workflow, name);
};
const jobBudgetSeconds = (job) => Number(job.match(/\n    timeout-minutes: (\d+)\n/)[1]) * 60;
function stepBudgetSeconds(job, name, platform = "Windows") {
  const step = job.split(`      - name: ${name}\n`)[1]?.split(/\n      - /)[0];
  assert.ok(step, `job must retain ${name}`);
  const value = step.match(/^\s+timeout-minutes: (.+)$/m)?.[1]?.trim();
  if (/^\d+$/.test(value)) return Number(value) * 60;
  const conditional = value?.match(/^\$\{\{ runner\.os == '([^']+)' && (\d+) \|\| (\d+) \}\}$/);
  assert.ok(conditional, `${name} must have a bounded literal or platform timeout`);
  return Number(platform === conditional[1] ? conditional[2] : conditional[3]) * 60;
}

test("Windows platform compilation and execution fit distinct finite budgets", () => {
  const { ci } = deadlinesJson;
  const build = workflowJob("native-test-build");
  const run = workflowJob("native-rust-tests");
  assert.equal(
    stepBudgetSeconds(build, "Precompile native Rust test targets"),
    ci.testPrecompileStep,
  );
  assert.equal(stepBudgetSeconds(run, "Run platform-specific Rust tests"), ci.platformRustStep);
  assert.equal(jobBudgetSeconds(build), ci.platformRustCompileJob);
  assert.equal(jobBudgetSeconds(run), ci.platformRustWindowsJob);
  assert.match(workflowJob("tests-gate"), /native-rust-tests/);
});

test("current native API budgets fit completed Windows setup and Rust work", () => {
  const observed = JSON.parse(
    readFileSync(
      path.join(
        root,
        "test-cases/rust-validation/fixture/windows-native-api-completed-timing.json",
      ),
      "utf8",
    ),
  );
  const job = workflowJob("native-api-tests");
  const api = stepBudgetSeconds(job, "Run real N-API API test", "Windows");
  assert.equal(observed.platformStepConclusion, "success");
  assert.equal(observed.apiStepConclusion, "failure");
  assert.equal(observed.apiStepTimeoutSeconds, 300);
  assert.equal(observed.testFiles.passed, observed.testFiles.total);
  assert.equal(observed.tests.failed, 0);
  assert.equal(observed.tests.passed + observed.tests.skipped, observed.tests.total);
  assert.ok(observed.reportedTestDurationSeconds > observed.apiStepTimeoutSeconds);
  assert.ok(api >= observed.reportedTestDurationSeconds + observed.startupTeardownReserveSeconds);
  assert.ok(api <= 600, "keep the Windows API phase bounded to ten minutes");
  assert.equal(stepBudgetSeconds(job, "Run real N-API API test", "macOS"), 600);
  assert.ok(jobBudgetSeconds(job) >= api + observed.postJobReserveSeconds);
  assert.ok(jobBudgetSeconds(job) <= 3900);
  assert.match(job, /node \.github\/scripts\/report-native-api-tests\.mts/);
  assert.match(job, /Upload real N-API test durations/);
});

test("Windows API deadline includes startup and teardown for the expanded suite", () => {
  const observed = JSON.parse(
    readFileSync(
      path.join(
        root,
        "test-cases/rust-validation/fixture/windows-native-api-grown-suite-timing.json",
      ),
      "utf8",
    ),
  );
  const job = workflowJob("native-api-tests");
  const api = stepBudgetSeconds(job, "Run real N-API API test", "Windows");
  assert.equal(observed.apiStepConclusion, "failure");
  assert.equal(observed.apiStepTimeoutSeconds, 360);
  assert.equal(observed.testFiles.passed, observed.testFiles.total);
  assert.equal(observed.tests.failed, 0);
  assert.equal(observed.tests.passed + observed.tests.skipped, observed.tests.total);
  assert.ok(observed.reportedTestDurationSeconds >= observed.apiStepTimeoutSeconds - 2);
  assert.ok(api >= observed.reportedTestDurationSeconds + observed.startupTeardownReserveSeconds);
  assert.ok(api <= 600, "retain a bounded ten-minute API phase");
  assert.equal(stepBudgetSeconds(job, "Run real N-API API test", "macOS"), 600);
  assert.ok(jobBudgetSeconds(job) >= api + observed.postJobReserveSeconds);
  assert.ok(jobBudgetSeconds(job) <= 3900);
  assert.match(job, /report-native-api-tests\.mts target\/native-api-tests\.json target/);
});

test("main runs every crate command and both platforms without a package selector", () => {
  const ci = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml")).jobs;
  const rust = readWorkflow(path.join(import.meta.dirname, "../workflows/rust-main.yml")).jobs;
  for (const id of ["crate-tests", "napi-tests", "docs-tests"]) {
    const suite = rust[id];
    assert.equal(suite.if, undefined);
    for (const check of ci[id].steps.filter(
      (s) => s.name.startsWith("Test the ") || s.name === "Run Rust doctests",
    )) {
      const match = suite.steps.find((s) => s.run === check.run);
      assert.ok(match, check.name);
      assert.equal(match.if, undefined);
      assert.equal(match.env?.COVERAGE_PACKAGES, undefined);
    }
  }
  for (const id of ["native-api", "native-tests"]) {
    assert.deepEqual(
      rust[id].strategy.matrix.include.map((item) => item.os),
      ["windows-2025", "macos-15"],
    );
    assert.equal(rust[id].if, undefined);
  }
  const api = rust["native-api"].steps.find((step) => step.id === "real-napi");
  const reference = ci["native-api-tests"].steps.find(
    (step) => step.name === "Run real N-API API test",
  );
  assert.equal(api.shell, "bash");
  const resolveAddon = reference.run.split("\n").find((line) => line.startsWith("addon_path="));
  assert.ok(resolveAddon);
  assert.deepEqual(api.run.trim().split("\n"), [
    resolveAddon,
    'NO_MISTAKES_TEST_NAPI_ADDON_PATH="$addon_path" node .github/scripts/native-api-shards.mts 1 1',
  ]);
  assert.ok(
    rust["native-tests"].steps.some(
      (s) => s.run === "node .github/scripts/native-test-archive.mts run 1 1",
    ),
  );
});

test("native main enforces the macOS timing limit and reports Windows durations", () => {
  const native = readWorkflow(path.join(root, ".github/workflows/rust-main.yml")).jobs[
    "native-api"
  ];
  const report = native.steps.find((s) => s.name === "Report real N-API test durations");
  const reference = readWorkflow(path.join(root, ".github/workflows/ci.yml")).jobs[
    "native-api-tests-macos"
  ].steps.find((s) => s.name === report.name);
  const command =
    "node .github/scripts/report-native-api-tests.mts target/native-api-tests.json target";
  assert.equal(reference.run, command + " --native-cpu");
  assert.deepEqual(report, {
    ...reference,
    run: command + " ${{ runner.os == 'Windows' && '--report-only' || '--native-cpu' }}",
  });
  assert.equal(native.steps.find((s) => s.name === "Run native API suite").id, "real-napi");
});
