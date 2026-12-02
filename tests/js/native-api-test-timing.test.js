const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const test = globalThis.test || require("node:test").test;
const { summarize, csv, markdown } = require("../../.github/scripts/report-native-api-tests.cjs");
const { analyzeLockEvents } = require("../../.github/scripts/native-api-lock-events.cjs");
const { LOCK_FREE_METHODS, installNativeApiLockTrace } = require("./native-api-lock-trace.js");

const fixtureDir = path.join(__dirname, "../../fixtures/ci/native-api-tests");
const helper = path.join(__dirname, "../../.github/scripts/report-native-api-tests.cjs");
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

test("analyzeLockEvents estimates hold and wait times purely from JS call spans", () => {
  const analyzed = analyzeLockEvents([
    {
      request: "checkJson (a)",
      lockKey: "k",
      startedAtMs: 100,
      endedAtMs: 500,
      acquiredAtMs: 999,
      heldMs: 1,
      waitMs: 1,
      blockedBy: [{ request: "fake" }],
    },
    {
      request: "checkJson (b)",
      lockKey: "k",
      startedAtMs: 200,
      endedAtMs: 600,
    },
  ]);
  assert.equal(analyzed[0].acquiredAtMs, 100);
  assert.equal(analyzed[0].waitMs, 0);
  assert.equal(analyzed[0].heldMs, 400);
  assert.deepEqual(analyzed[0].blockedBy, []);
  assert.equal(analyzed[1].acquiredAtMs, 500);
  assert.equal(analyzed[1].waitMs, 300);
  assert.equal(analyzed[1].heldMs, 100);
  assert.equal(analyzed[1].blockedBy.length, 1);
  assert.equal(analyzed[1].blockedBy[0].request, "checkJson (a)");
});

function snakeToCamel(name) {
  return name.replace(/_([a-z])/g, (_, ch) => ch.toUpperCase());
}

function collectRsFiles(dir) {
  const out = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...collectRsFiles(full));
    else if (entry.name.endsWith(".rs")) out.push(full);
  }
  return out;
}

test("LOCK_FREE_METHODS matches pure, independent, and primitive N-API bindings", () => {
  const napiSrc = path.join(__dirname, "../../crates/no-mistakes-napi/src");
  const derived = new Set();
  const macroRe =
    /json_binding!\s*\(\s*\w+\s*,\s*"([^"]+)"\s*,[^)]*,\s*(pure|independent)\s*,?\s*\)/g;
  for (const file of collectRsFiles(napiSrc)) {
    if (file.endsWith("binding_macro.rs")) continue;
    const text = fs.readFileSync(file, "utf8");
    for (const match of text.matchAll(macroRe)) {
      derived.add(match[1]);
    }
  }
  const primitives = fs.readFileSync(path.join(napiSrc, "primitive_bindings.rs"), "utf8");
  for (const match of primitives.matchAll(/#\[cfg_attr\(not\(test\),\s*napi\)\]\s*pub fn (\w+)/g)) {
    derived.add(snakeToCamel(match[1]));
  }
  assert.deepEqual([...LOCK_FREE_METHODS].sort(), [...derived].sort());
});

test("lock trace excludes lock-free pure and primitive N-API methods", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "native-api-lock-trace-"));
  const addonPath = path.join(fixtureDir, "runner/lock-free-addon.cjs");
  const logPath = path.join(dir, "events.jsonl");
  delete require.cache[require.resolve(addonPath)];
  try {
    assert.equal(installNativeApiLockTrace({ addonPath, logPath }), true);
    const fakeAddon = require(addonPath);
    fakeAddon.parsePostgresSqlJson(Buffer.from("{}"));
    fakeAddon.extractExecutedPostgresSqlJson(Buffer.from("{}"));
    fakeAddon.lockStatusJson(Buffer.from("{}"));
    assert.equal(fs.existsSync(logPath), false);
    fakeAddon.checkJson(Buffer.from("{}"));
    const lines = fs.readFileSync(logPath, "utf8").trim().split("\n");
    assert.equal(lines.length, 1);
    assert.equal(JSON.parse(lines[0]).request, "checkJson");
  } finally {
    delete require.cache[require.resolve(addonPath)];
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
