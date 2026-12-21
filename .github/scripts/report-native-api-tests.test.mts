import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { summarize, csv, markdown } from "./report-native-api-tests.mts";
import { readWorkflow } from "./workflow-contract.mts";
import { test } from "node:test";

const fixtureDir = path.join(import.meta.dirname, "../../fixtures/ci/native-api-tests");
const helper = path.join(import.meta.dirname, "report-native-api-tests.mts");
const fixture = (name) =>
  JSON.parse(fs.readFileSync(path.join(fixtureDir, `${name}.json`), "utf8"));

test("reports every completed and skipped test while keeping the 5s boundary exclusive", () => {
  const result = summarize(fixture("valid"));
  assert.equal(result.completed.length, 2);
  assert.equal(result.slowPassed.length, 0);
  assert.deepEqual(
    result.ranked.map((row) => row.durationMs),
    [4999.9, 1200.5],
  );
  assert.match(csv(result.rows), /"optional native case","pending",""/);
  // Node 20 is supported and has no Object.groupBy. Keep artifact rendering portable.
  const groupBy = Object.groupBy;
  try {
    Object.groupBy = undefined;
    assert.match(
      markdown(result),
      /Completed: 2; passed: 2; failed: 0; skipped: 0; pending: 1; todo: 0/,
    );
  } finally {
    Object.groupBy = groupBy;
  }
});

test("the CLI writes complete timing artifacts and rejects a passed test at 5s", () => {
  const outputDir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-timing-"));
  try {
    const completed = spawnSync(
      process.execPath,
      [helper, path.join(fixtureDir, "slow.json"), outputDir],
      { encoding: "utf8" },
    );
    assert.equal(completed.status, 1);
    assert.match(completed.stderr, /1 passed real N-API test\(s\) reached 5000 ms/);
    assert.match(
      fs.readFileSync(path.join(outputDir, "native-api-tests-durations.csv"), "utf8"),
      /"slow parity","passed","5000"/,
    );
    assert.match(
      fs.readFileSync(path.join(outputDir, "native-api-tests-summary.md"), "utf8"),
      /\| 5000\.0 \| passed \| slow parity \|/,
    );
  } finally {
    fs.rmSync(outputDir, { recursive: true, force: true });
  }
});

test("missing measurements and empty reports fail explicitly", () => {
  assert.throws(
    () => summarize(fixture("missing-duration")),
    /Completed test has no finite duration/,
  );
  assert.throws(
    () => summarize(fixture("empty-duration")),
    /Completed test has no finite duration/,
  );
  assert.throws(() => summarize(fixture("empty")), /no testResults/);
});

test("report-only warns about slow tests and still writes all timing artifacts", () => {
  const outputDir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-timing-"));
  try {
    const completed = spawnSync(
      process.execPath,
      [helper, path.join(fixtureDir, "slow.json"), outputDir, "--report-only"],
      { encoding: "utf8" },
    );
    assert.equal(completed.status, 0, completed.stderr);
    assert.match(completed.stdout, /::warning::1 passed real N-API test\(s\) reached 5000 ms/);
    assert.match(completed.stdout, /Timing gate: report-only/);
    assert.match(
      fs.readFileSync(path.join(outputDir, "native-api-tests-durations.csv"), "utf8"),
      /"slow parity","passed","5000"/,
    );
    assert.match(
      fs.readFileSync(path.join(outputDir, "native-api-tests-summary.md"), "utf8"),
      /Passed tests at or above 5000 ms: 1/,
    );
  } finally {
    fs.rmSync(outputDir, { recursive: true, force: true });
  }
});

test("report-only still rejects missing measurements and unknown options", () => {
  const outputDir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-timing-"));
  try {
    for (const [input, option, error] of [
      ["missing-duration", "--report-only", /Completed test has no finite duration/],
      ["empty", "--report-only", /no testResults/],
      ["valid", "--report-onyl", /usage:/],
    ]) {
      const completed = spawnSync(
        process.execPath,
        [helper, path.join(fixtureDir, `${input}.json`), outputDir, option],
        { encoding: "utf8" },
      );
      assert.equal(completed.status, 1, `${input}: ${completed.stdout}`);
      assert.match(completed.stderr, error);
    }
  } finally {
    fs.rmSync(outputDir, { recursive: true, force: true });
  }
});

test("a failing test remains visible without triggering the passed-test timing gate", () => {
  const result = summarize(fixture("failed"));
  assert.equal(result.slowPassed.length, 0);
  assert.equal(result.ranked[0].status, "failed");
  assert.equal(result.ranked[0].durationMs, 20009);
  assert.match(markdown(result), /\| 20009\.0 \| failed \| timed out SQL verdict \|/);
});

test("an over-budget test blocked behind a long lock holder names that holder and its runtime", () => {
  const outputDir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-timing-"));
  try {
    const completed = spawnSync(
      process.execPath,
      [
        helper,
        path.join(fixtureDir, "slow-blocked.json"),
        outputDir,
        "--lock-events",
        path.join(fixtureDir, "slow-blocked-locks.jsonl"),
      ],
      { encoding: "utf8" },
    );
    assert.equal(completed.status, 1);
    assert.match(
      completed.stderr,
      /blocked parity test blocked by checkJson \(test-cases\/rules\/large-fixture\) \(test: oversized holder test\) estimated call duration 4900\.0 ms \(may include queue\/lock wait\)/,
    );
    const summaryMd = fs.readFileSync(path.join(outputDir, "native-api-tests-summary.md"), "utf8");
    assert.match(summaryMd, /#### Lock attribution for over-budget tests/);
    assert.match(
      summaryMd,
      /Hold and wait times are estimated from JS-side call spans on the same lock key\./,
    );
    assert.match(
      summaryMd,
      /`blocked parity test` \(5050\.0 ms total, estimated wait 4850\.0 ms\): blocked by checkJson \(test-cases\/rules\/large-fixture\) \(test: oversized holder test\) estimated call duration 4900\.0 ms \(may include queue\/lock wait\)\./,
    );
  } finally {
    fs.rmSync(outputDir, { recursive: true, force: true });
  }
});

test("macOS gates PR and main native calls on CPU while Windows remains report-only", () => {
  const ci = readWorkflow(path.join(import.meta.dirname, "../workflows/ci.yml"));
  const mainWorkflow = readWorkflow(path.join(import.meta.dirname, "../workflows/rust-main.yml"));
  const reporter = (job) =>
    job.steps.find((step) => step.name === "Report real N-API test durations").run;
  const command =
    "node .github/scripts/report-native-api-tests.mts target/native-api-tests.json target";
  assert.equal(reporter(ci.jobs["native-api-tests-macos"]), command + " --native-cpu");
  assert.equal(
    reporter(mainWorkflow.jobs["native-api"]),
    command + " ${{ runner.os == 'Windows' && '--report-only' || '--native-cpu' }}",
  );
  assert.ok(reporter(ci.jobs["native-api-tests"]).includes("--report-only"));
});

test("the native CPU gate rejects exactly 5000 ms of CPU", (t) => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-cpu-limit-"));
  t.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const result = spawnSync(
    process.execPath,
    [
      helper,
      path.join(fixtureDir, "valid.json"),
      directory,
      "--native-cpu",
      "--lock-events",
      path.join(fixtureDir, "macos-cpu-limit.jsonl"),
    ],
    { encoding: "utf8", env: { ...process.env, GITHUB_STEP_SUMMARY: "" } },
  );
  assert.equal(result.status, 1);
  assert.match(result.stderr, /1 real N-API call\(s\) reached 5000 ms CPU/);
});
