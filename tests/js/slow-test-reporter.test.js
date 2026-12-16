const assert = require("node:assert/strict");

test("the CI reporter names only unfinished tests, once per slow test", async () => {
  const { default: SlowTestReporter } = await import("./slow-test-reporter.mjs");
  const reporter = new SlowTestReporter();
  const module = { relativeModuleId: "suite.test.js" };
  const fast = { module, id: "1", fullName: "suite > fast" };
  const slow = { module, id: "2", fullName: "suite > slow" };
  vi.useFakeTimers();
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  try {
    reporter.onTestCaseReady(fast);
    reporter.onTestCaseReady(slow);
    reporter.onTestCaseResult(fast);
    vi.advanceTimersByTime(4_999);
    assert.equal(log.mock.calls.length, 0);
    vi.advanceTimersByTime(10_000);
    assert.deepEqual(log.mock.calls, [["Still running after 5s: suite.test.js > suite > slow"]]);
    reporter.onTestCaseResult(slow);
  } finally {
    log.mockRestore();
    vi.useRealTimers();
  }
});

test("Vitest dispatches the CI reporter before the case finishes", async () => {
  const { execFile } = require("node:child_process");
  const { promisify } = require("node:util");
  const { resolve, dirname } = require("node:path");
  const script = require("../../package.json").scripts["test:ci"];
  const registration = script
    .split(/\s+/)
    .find((arg) => arg === "--reporter=./tests/js/slow-test-reporter.mjs");
  assert.ok(registration, "test:ci must register the slow-test reporter");
  const vitest = resolve(dirname(require.resolve("vitest/package.json")), "vitest.mjs");
  const { stderr } = await promisify(execFile)(
    process.execPath,
    [
      vitest,
      "run",
      "--root",
      "tests/js/fixtures/slow-reporter",
      "--reporter=" + resolve(registration.slice("--reporter=".length)),
    ],
    {
      cwd: resolve(__dirname, "../.."),
      timeout: 20000,
      killSignal: "SIGKILL",
      env: { ...process.env, NO_COLOR: "1" },
    },
  );
  assert.match(
    stderr,
    /Still running after 5s: dispatch\.test\.mjs > pending bundle[\s\S]*bundle finished/,
    stderr,
  );
});
