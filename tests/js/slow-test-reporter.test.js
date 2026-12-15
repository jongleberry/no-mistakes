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
