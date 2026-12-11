import assert from "node:assert/strict";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { main, summarize } from "./report-native-api-tests.mts";

const root = path.resolve(import.meta.dirname, "../..");
const fixture = path.join(root, "fixtures/ci/native-api-tests/runner");

test("Linux reports the historical wall-time breach and fails on injected native CPU work", (t) => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-cpu-"));
  t.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const args = [path.join(fixture, "../issue-6458.json"), directory];
  const logPath = path.join(directory, "native-api-lock-events.jsonl");
  const nativeArgs = [...args, "--native-cpu", "--lock-events", logPath];
  const write = t.mock.method(process.stdout, "write", () => true);
  // Leave GitHub's step summary to the workflow steps being tested.
  const previousSummary = process.env.GITHUB_STEP_SUMMARY;
  process.env.GITHUB_STEP_SUMMARY = "";
  t.after(() => {
    if (previousSummary === undefined) delete process.env.GITHUB_STEP_SUMMARY;
    else process.env.GITHUB_STEP_SUMMARY = previousSummary;
  });

  assert.throws(() => main(args), /1 passed real N-API test\(s\) reached 5000 ms/);
  main([...args, "--native-cpu", "--lock-events", path.join(fixture, "../sample-cpu.jsonl")]);
  const historical = fs.readFileSync(path.join(directory, "native-api-tests-summary.md"), "utf8");
  assert.match(historical, /Passed tests at or above 5000 ms: 1/);
  assert.match(historical, /Native calls measured: 1\. At or above 5000 ms CPU: 0/);
  assert.match(historical, /\| 17211\.1 \| passed \| compiled reusable workflow/);

  const injected = spawnSync(process.execPath, [path.join(fixture, "inject-cpu.cjs"), logPath], {
    encoding: "utf8",
    timeout: 25_000,
  });
  assert.equal(injected.status, 0, `${injected.error ?? ""}\n${injected.stderr}`);
  assert.throws(() => main(nativeArgs), /1 real N-API call\(s\) reached 5000 ms CPU/);
  const regression = fs.readFileSync(path.join(directory, "native-api-tests-summary.md"), "utf8");
  assert.match(regression, /Native calls measured: 1\. At or above 5000 ms CPU: 1/);
  assert.match(regression, /ms CPU: checkJson/);

  main([...nativeArgs, "--report-only"]);
  assert.match(String(write.mock.calls.at(-1)?.arguments[0]), /::warning::1 real N-API call/);
  assert.throws(() => main([...args, "--native-cpu", "--native-cpu"]), /usage:/);
});

test("the native CPU gate rejects a missing, empty, or unmeasured trace", (t) => {
  const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-missing-cpu-"));
  t.after(() => fs.rmSync(directory, { recursive: true, force: true }));
  const input = path.join(fixture, "../valid.json");
  const args = [input, directory, "--native-cpu", "--lock-events"];
  const error = /Expected native calls but measured none/;
  for (const trace of [
    path.join(directory, "missing.jsonl"),
    path.join(fixture, "../empty-lock-events.jsonl"),
    path.join(fixture, "../slow-blocked-locks.jsonl"),
  ]) {
    const run = spawnSync(
      process.execPath,
      [path.join(import.meta.dirname, "report-native-api-tests.mts"), ...args, trace],
      { encoding: "utf8", env: { ...process.env, GITHUB_STEP_SUMMARY: "" } },
    );
    assert.equal(run.status, 1, `${trace}: ${run.error ?? ""}\n${run.stdout}\n${run.stderr}`);
    assert.match(run.stderr, error);
    assert.ok(run.stderr.includes(trace));
    assert.match(run.stdout, /Native calls measured: 0/);
  }
  t.mock.method(process.stdout, "write", () => true);
  t.mock.method(fs, "appendFileSync", () => {});
  assert.throws(() => main([...args, path.join(directory, "missing.jsonl")]), error);
});

test("real native runs serialize files while mock runs retain parallelism", () => {
  for (const [addon, expected] of [
    ["/synthetic/addon.node", { fileParallelism: false, testTimeout: 30_000 }],
    ["", { fileParallelism: true, testTimeout: 30_000 }],
  ]) {
    const result = spawnSync(process.execPath, [path.join(fixture, "config-probe.cjs")], {
      cwd: root,
      encoding: "utf8",
      timeout: 20_000,
      env: { ...process.env, NO_MISTAKES_TEST_NAPI_ADDON_PATH: addon },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(JSON.parse(result.stdout), expected);
  }
});

test(
  "a passing native call over the wall-time budget clears the CPU gate while the timing report retains its duration",
  { timeout: 30_000 },
  () => {
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-timing-"));
    const reportPath = path.join(directory, "vitest.json");
    const artifacts = path.join(directory, "artifacts");
    const env = {
      ...process.env,
      NO_MISTAKES_TEST_NAPI_ADDON_PATH: "/synthetic/addon.node",
      NO_MISTAKES_NATIVE_API_LOCK_LOG: path.join(directory, "native-api-lock-events.jsonl"),
      GITHUB_STEP_SUMMARY: "",
    };
    try {
      const vitest = path.join(path.dirname(fileURLToPath(import.meta.resolve("vitest/package.json"))), "vitest.mjs");
      const run = spawnSync(
        process.execPath,
        [
          vitest,
          "run",
          "--config",
          path.join(fixture, "vitest.config.cjs"),
          "--coverage=false",
          "--reporter=json",
          "--outputFile",
          reportPath,
        ],
        { cwd: root, env, encoding: "utf8", timeout: 20_000 },
      );
      assert.equal(run.status, 0, `${run.error ?? ""}\n${run.stdout}\n${run.stderr}`);
      const report = JSON.parse(fs.readFileSync(reportPath, "utf8"));
      assert.equal(report.numTotalTests, 1);
      assert.equal(report.numPassedTests, 1);
      assert.equal(report.numFailedTests, 0);
      const summary = summarize(report);
      assert.equal(summary.rows.length, 1);
      assert.equal(summary.slowPassed.length, 1);
      assert.equal(summary.slowPassed[0].name, "injected slow body exceeds the native timing gate");
      assert.equal(summary.slowPassed[0].status, "passed");
      assert.ok(summary.slowPassed[0].durationMs >= 5_000);

      const gate = spawnSync(
        process.execPath,
        [path.join(import.meta.dirname, "report-native-api-tests.mts"), reportPath, artifacts],
        { cwd: root, env, encoding: "utf8", timeout: 20_000 },
      );
      assert.equal(gate.status, 1, `${gate.error ?? ""}\n${gate.stdout}\n${gate.stderr}`);
      const markdown = fs.readFileSync(path.join(artifacts, "native-api-tests-summary.md"), "utf8");
      assert.match(markdown, /Passed tests at or above 5000 ms: 1\./);
      assert.match(markdown, /Timing gate: enforced\./);
      const csv = fs.readFileSync(path.join(artifacts, "native-api-tests-durations.csv"), "utf8");
      assert.equal(csv.trim().split("\n").length, 2);
      assert.ok(csv.includes('"injected slow body exceeds the native timing gate","passed"'));

      const cpuGate = spawnSync(
        process.execPath,
        [
          path.join(import.meta.dirname, "report-native-api-tests.mts"),
          reportPath,
          artifacts,
          "--native-cpu",
        ],
        { cwd: root, env, encoding: "utf8", timeout: 20_000 },
      );
      assert.equal(cpuGate.status, 0, cpuGate.stderr);
      assert.match(cpuGate.stdout, /Native calls measured: 1\. At or above 5000 ms CPU: 0/);
      assert.match(cpuGate.stdout, /Passed tests at or above 5000 ms: 1/);
    } finally {
      fs.rmSync(directory, { recursive: true, force: true });
    }
  },
);

test(
  "a request blocked behind a long lock holder names that holder in the timing report",
  { timeout: 30_000 },
  () => {
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-blocked-holder-"));
    const reportPath = path.join(directory, "native-api-tests.json");
    const lockLogPath = path.join(directory, "native-api-lock-events.jsonl");
    const artifacts = path.join(directory, "artifacts");
    const env = {
      ...process.env,
      NO_MISTAKES_TEST_NAPI_ADDON_PATH: "/synthetic/addon.node",
      NO_MISTAKES_NATIVE_API_LOCK_LOG: lockLogPath,
      GITHUB_STEP_SUMMARY: "",
    };
    try {
      const vitest = path.join(path.dirname(fileURLToPath(import.meta.resolve("vitest/package.json"))), "vitest.mjs");
      const run = spawnSync(
        process.execPath,
        [
          vitest,
          "run",
          "--config",
          path.join(fixture, "blocked-holder/vitest.config.cjs"),
          "--coverage=false",
          "--reporter=json",
          "--outputFile",
          reportPath,
        ],
        { cwd: root, env, encoding: "utf8", timeout: 25_000 },
      );
      assert.equal(run.status, 0, `${run.error ?? ""}\n${run.stdout}\n${run.stderr}`);
      assert.ok(fs.existsSync(lockLogPath), "lock trace log should be written during the run");
      const calls = fs
        .readFileSync(lockLogPath, "utf8")
        .trim()
        .split("\n")
        .map((line) => JSON.parse(line));
      assert.deepEqual(
        calls.map((call) => call.cpuMs),
        [null, null],
      );

      const gate = spawnSync(
        process.execPath,
        [path.join(import.meta.dirname, "report-native-api-tests.mts"), reportPath, artifacts],
        { cwd: root, env, encoding: "utf8", timeout: 20_000 },
      );
      assert.equal(gate.status, 1, `${gate.error ?? ""}\n${gate.stdout}\n${gate.stderr}`);
      assert.match(
        gate.stderr,
        /nested lock suite blocked request crosses budget behind holder blocked by checkJson \(fixtures\/oversized-holder\) \(test: nested lock suite > long lock holder request\) estimated call duration \d+\.\d ms \(may include queue\/lock wait\)/,
      );
      const markdown = fs.readFileSync(path.join(artifacts, "native-api-tests-summary.md"), "utf8");
      assert.match(markdown, /#### Lock attribution for over-budget tests/);
      assert.match(
        markdown,
        /Hold and wait times are estimated from JS-side call spans on the same lock key\./,
      );
      assert.match(
        markdown,
        /blocked by checkJson \(fixtures\/oversized-holder\) \(test: nested lock suite > long lock holder request\) estimated call duration \d+\.\d ms \(may include queue\/lock wait\)/,
      );
    } finally {
      fs.rmSync(directory, { recursive: true, force: true });
    }
  },
);
