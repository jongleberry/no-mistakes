import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { cases } from "../../tests/js/hosted-check-fixtures.cjs";
import { aggregate, formatSummary, parseTime } from "./hosted-check-metrics.mts";
import { reportedSample } from "./hosted-check-runtime.mts";
import { test } from "node:test";

test("retains deadline failures and GNU time resource measurements", () => {
  const sample = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/deadline.time"), "utf8"),
  );
  assert.deepEqual(sample, {
    elapsed: 180.12,
    user: 304.24,
    system: 5.1,
    rss_kib: 819200,
    exit: 124,
  });
  assert.throws(() => parseTime("elapsed=1\n"), /Missing GNU time field/);
});

test("includes censored timeouts in the observed tail instead of dropping them", () => {
  const sample = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/deadline.time"), "utf8"),
  );
  const values = [100, 110, 120, 130, 140].map((elapsed) => ({
    ...sample,
    elapsed,
    exit: 0,
    user: 200,
    system: 4,
    rss_kib: 409600,
  }));
  const result = aggregate([...values, sample]);
  assert.equal(result.n, 6);
  assert.equal(result.passed, 5);
  assert.equal(result.timeouts, 1);
  assert.equal(result.max, 180.12);
  assert.equal(result.p95, 180.12);
  assert.equal(result.resourceCount, 5);
  assert.equal(result.userMax, 200);
  assert.equal(result.systemMax, 4);
  assert.equal(result.rssMaxKiB, 409600);
  assert.throws(() => aggregate([]), /empty sample/);
});

test("preserves a SIGKILL timeout even when GNU time reports zero exit", () => {
  const text = readFileSync(
    join(import.meta.dirname, "../../fixtures/hosted-check/killed.time"),
    "utf8",
  );
  const sample = parseTime(text, 137);
  assert.equal(sample.timeExit, 0);
  assert.equal(sample.exit, 137);
  assert.equal(aggregate([sample]).timeouts, 1);
});

test("resource maxima retain completed failures and exclude both timeout statuses", () => {
  const deadline = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/deadline.time"), "utf8"),
  );
  const killed = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/killed.time"), "utf8"),
    137,
  );
  const completed = { ...deadline, elapsed: 100, exit: 0, user: 10, system: 1, rss_kib: 100 };
  const findings = { ...completed, elapsed: 150, exit: 1, user: 20, system: 2, rss_kib: 200 };
  const result = aggregate([completed, findings, deadline, killed]);
  assert.equal(result.n, 4);
  assert.equal(result.passed, 1);
  assert.equal(result.timeouts, 2);
  assert.equal(result.max, Math.max(deadline.elapsed, killed.elapsed));
  assert.equal(result.p95, result.max);
  assert.equal(result.resourceCount, 2);
  assert.equal(result.userMax, 20);
  assert.equal(result.systemMax, 2);
  assert.equal(result.rssMaxKiB, 200);
  assert.match(formatSummary([{ key: "mixed", ...result }]), /\| 2 \| 20 \| 2 \| 22 \| 200 \|/);
});

test("all-censored samples retain outcomes with null resources and n/a rendering", () => {
  const deadline = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/deadline.time"), "utf8"),
  );
  const killed = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/killed.time"), "utf8"),
    137,
  );
  const result = aggregate([deadline, killed]);
  assert.equal(result.n, 2);
  assert.equal(result.passed, 0);
  assert.equal(result.timeouts, 2);
  assert.equal(result.resourceCount, 0);
  assert.equal(result.userMax, null);
  assert.equal(result.systemMax, null);
  assert.equal(result.rssMaxKiB, null);
  const markdown = formatSummary([{ key: "censored", ...result }]);
  assert.match(markdown, /\| Resource n \|/);
  assert.match(markdown, /\| 0 \| n\/a \| n\/a \| n\/a \| n\/a \|/);
  assert.doesNotMatch(markdown, /Infinity|\| null \|/);
});

test("signals and missing numeric wrapper statuses never supply resource maxima", () => {
  const measured = parseTime(
    readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/killed.time"), "utf8"),
  );
  const signaled = aggregate([
    { ...measured, exit: 0, signal: "SIGKILL" },
    { ...measured, exit: 1, signal: "SIGTERM" },
  ]);
  assert.equal(signaled.resourceCount, 0);
  assert.equal(signaled.passed, 0);
  assert.equal(signaled.userMax, null);
  const missing = aggregate([
    parseTime(
      readFileSync(join(import.meta.dirname, "../../fixtures/hosted-check/killed.time"), "utf8"),
      null,
    ),
    { ...measured, exit: undefined },
    { ...measured, exit: "0" },
  ]);
  assert.equal(missing.resourceCount, 0);
  assert.equal(missing.rssMaxKiB, null);
});

test("CPU maxima sum user and system within each sample", () => {
  const result = aggregate(cases.cpuMax);
  assert.equal(result.userMax, 100);
  assert.equal(result.systemMax, 100);
  assert.equal(result.cpuMax, 101);
  assert.notEqual(result.cpuMax, result.userMax + result.systemMax);
});

test("aggregation agrees for raw and reported unreaped samples", () => {
  const raw = parseTime(
    readFileSync(
      join(import.meta.dirname, "../../fixtures/hosted-check/unreaped-analyzer.time"),
      "utf8",
    ),
  );
  for (const status of [
    { exit: 124 },
    { exit: 137 },
    { exit: 0, signal: "SIGTERM" },
    { exit: null },
  ]) {
    const measured = { ...raw, ...status };
    assert.deepEqual(aggregate([reportedSample(measured)]), aggregate([measured]));
  }
});
