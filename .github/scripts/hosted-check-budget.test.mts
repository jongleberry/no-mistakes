import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { cases, samplePair } from "../../tests/js/hosted-check-fixtures.cjs";
import {
  budgetReport,
  calibratedBudget,
  enforceBudget,
  pairedReport,
  relativeLimits,
} from "./hosted-check-budget.mts";
import { successful } from "./hosted-check-runtime.mts";
import { test } from "node:test";

// Constant and noisy measurements pin the actual calibration arithmetic, not a guessed percentage.
test("calibrates wall/RSS headroom from six fresh samples and rejects slowed candidates", () => {
  const samples = cases.noisy;
  const budget = calibratedBudget(samples);
  assert.equal(budget.wallSeconds, 15);
  assert.equal(budget.rssKiB, 150);
  assert.equal(budget.sampleCount, 6);
  assert.ok(budget.wallSecondsMargin > 0);
  assert.equal(budget.rssKiBMargin, budget.wallSecondsMargin * 10);
  enforceBudget(samples, budget);
  assert.throws(() => enforceBudget([{ ...samples[0], elapsed: 30 }], budget), /elapsed.*exceeds/);
  assert.throws(() => enforceBudget([{ ...samples[0], rss_kib: 300 }], budget), /rss_kib.*exceeds/);
  assert.throws(() => enforceBudget(samples, undefined), /Missing calibrated budget/);
  assert.throws(
    () => enforceBudget(samples, { ...budget, wallSeconds: null, wallSecondsMargin: null }),
    /Invalid budget/,
  );
  assert.throws(() => enforceBudget([{ ...samples[0], exit: 124 }], budget), /did not complete/);
  assert.throws(() => enforceBudget([{ ...samples[0], rss_kib: NaN }], budget), /rss_kib/);
  assert.throws(() => enforceBudget([{ ...samples[0], rss_kib: 0 }], budget), /rss_kib/);
  assert.throws(() => enforceBudget(samples, { ...budget, wallSeconds: null }), /Invalid budget/);
  assert.throws(() => enforceBudget(samples, { ...budget, rssKiBMargin: -1 }), /Invalid budget/);
  assert.throws(() => calibratedBudget(samples.slice(1)), /six completed/);
  assert.throws(() => calibratedBudget(samples.map((s) => ({ ...s, exit: 1 }))), /six completed/);
  assert.throws(
    () => calibratedBudget(samples.map((s) => ({ ...s, rss_kib: 0 }))),
    /Invalid calibration/,
  );
});

// Identical samples have σ of 0, so the margin is the relative floor.
test("widens a quiet cohort to the relative wall and RSS floors", () => {
  const samples = cases.healthy;
  const budget = calibratedBudget(samples);
  assert.equal(budget.wallSecondsStddev, 0);
  assert.equal(budget.rssKiBStddev, 0);
  assert.equal(budget.wallSecondsMargin, 10);
  assert.equal(budget.rssKiBMargin, 20);
  enforceBudget([{ ...samples[0], elapsed: 110, rss_kib: 1020 }], budget);
  assert.throws(
    () => enforceBudget([{ ...samples[0], elapsed: 110.01 }], budget),
    /elapsed 110.01 exceeds calibrated limit 110/,
  );
  assert.throws(
    () => enforceBudget([{ ...samples[0], rss_kib: 1020.01 }], budget),
    /rss_kib 1020.01 exceeds calibrated limit 1020/,
  );
});

// Synthetic saved samples exercise completion beyond the historical collection cap.
// Increasing collection time must not silently widen an enforced regression budget.
test("calibrates completed runs beyond 180 seconds while enforcing measured budgets", () => {
  const samples = JSON.parse(
    readFileSync(
      join(import.meta.dirname, "../../fixtures/hosted-check/completed-over-180.json"),
      "utf8",
    ),
  );
  assert.ok(samples.every(successful));
  const budget = calibratedBudget(samples);
  assert.equal(budget.wallSeconds, 186);
  enforceBudget(samples, budget);
  const slower = { ...samples[0], elapsed: 250 };
  assert.equal(successful(slower), true);
  assert.throws(() => enforceBudget([slower], budget), /elapsed 250 exceeds calibrated limit/);
  assert.throws(
    () => enforceBudget([{ ...samples[0], rss_kib: 1000 }], budget),
    /rss_kib.*exceeds/,
  );
  assert.equal(successful({ ...samples[0], deadlineSeconds: 180 }), false);
  assert.throws(
    () => calibratedBudget(samples.map((sample) => ({ ...sample, exit: 124 }))),
    /six completed/,
  );
});

test("retains valid calibration proposals and reports every failed cohort", () => {
  const fixtures = [
    "22edf4bfe0a782ac0d030c916dedfd6f8acb499c",
    "92d0a2061bde8d260aa0b86a2d71110ece1a43ca",
  ];
  const groups = new Map();
  for (const commit of fixtures) {
    for (const jobs of ["1", "4", "auto"]) {
      for (const variant of ["baseline", "candidate"]) {
        groups.set(`${commit}/${jobs}/${variant}`, samplePair(cases.noisy, variant, commit, jobs));
      }
    }
  }
  const budgets = Object.fromEntries(
    fixtures.flatMap((commit) =>
      ["1", "4", "auto"].map((jobs) => [`${commit}/${jobs}`, calibratedBudget(cases.noisy)]),
    ),
  );
  const calibration = budgetReport(groups, budgets, true);
  assert.deepEqual(calibration.failures, []);
  assert.equal(Object.keys(calibration.proposed).length, 6);
  const failed = `${fixtures[0]}/1/candidate`,
    slowed = `${fixtures[0]}/4/candidate`;
  groups.set(
    failed,
    groups.get(failed).map((value, index) => (index ? value : { ...value, exit: 124 })),
  );
  groups.set(
    slowed,
    groups.get(slowed).map((value, index) => (index ? value : { ...value, elapsed: 50 })),
  );
  groups.delete(`${fixtures[1]}/auto/baseline`);
  const report = budgetReport(groups, budgets, false);
  assert.equal(report.failures.length, 3);
  assert.ok(report.failures.some((failure) => failure.includes("Candidate did not complete")));
  assert.ok(report.failures.some((failure) => failure.includes("elapsed 50 exceeds")));
  assert.ok(report.failures.some((failure) => failure.includes(`${fixtures[1]}/auto/baseline`)));
  assert.equal(Object.keys(report.proposed).length, 5);
  assert.ok(report.proposed[`${fixtures[1]}/auto`]);
  assert.equal(report.proposed[`${fixtures[0]}/1`], undefined);
});

test("saved CPU-only 36x regression fails below the wall collection cap", () => {
  const budget = calibratedBudget(cases.healthy);
  assert.ok(cases.cpuSlow36.every(successful));
  assert.equal(cases.cpuSlow36[0].elapsed, cases.healthy[0].elapsed);
  assert.equal(cases.cpuSlow36[0].rss_kib, cases.healthy[0].rss_kib);
  assert.throws(() => enforceBudget(cases.cpuSlow36, budget), /cpu 360 exceeds/);
  assert.throws(
    () =>
      pairedReport(
        samplePair(cases.healthy, "baseline"),
        samplePair(cases.cpuSlow36, "candidate"),
        budget,
      ),
    /cpuSeconds ratio 36 exceeds/,
  );
});

test("frozen paired budgets reject release-relative wall, CPU and RSS regressions", () => {
  const budget = calibratedBudget(cases.healthy);
  const baseline = samplePair(cases.healthy, "baseline");
  assert.ok(
    pairedReport(baseline, samplePair(cases.healthy, "candidate"), budget).every(
      (row) => row.status === "compared",
    ),
  );
  assert.throws(
    () => pairedReport(baseline, samplePair(cases.wallSlow, "candidate"), budget),
    /wallSeconds ratio 2 exceeds/,
  );
  assert.throws(
    () => pairedReport(baseline, samplePair(cases.rssSlow, "candidate"), budget),
    /rssKiB ratio 2 exceeds/,
  );
  assert.equal(relativeLimits(budget).wallSeconds, 0.1);
  assert.equal(relativeLimits(budget).rssKiB, 0.02);
});

test("censored baseline skips ratios without excusing an unhealthy candidate", () => {
  const budget = calibratedBudget(cases.healthy);
  const baseline = samplePair(cases.censored, "baseline");
  const report = pairedReport(baseline, samplePair(cases.healthy, "candidate"), budget);
  assert.ok(
    report.every((row) => row.status === "baseline-censored-or-failed" && row.ratios === null),
  );
  enforceBudget(cases.healthy, budget);
  assert.throws(() => enforceBudget(cases.cpuSlow36, budget), /cpu 360 exceeds/);
  assert.throws(
    () => pairedReport(baseline, samplePair(cases.failed, "candidate"), budget),
    /Candidate did not complete/,
  );
});

test("missing or zero CPU budgets fail closed", () => {
  const budget = calibratedBudget(cases.healthy);
  for (const invalid of [undefined, null, 0, NaN]) {
    assert.throws(
      () => enforceBudget(cases.healthy, { ...budget, cpuSeconds: invalid }),
      /Invalid budget: cpuSeconds/,
    );
    assert.throws(
      () => relativeLimits({ ...budget, cpuSeconds: invalid }),
      /paired calibration: cpuSeconds/,
    );
  }
  assert.throws(
    () => calibratedBudget(cases.healthy, { wallSeconds: 0.1, rssKiB: 0.02 }),
    /Invalid floor: cpuSeconds/,
  );
  const proposed = calibratedBudget(cases.healthy, {
    wallSeconds: 0.1,
    cpuSeconds: 0.05,
    rssKiB: 0.02,
  });
  assert.equal(proposed.cpuSecondsMargin, 0.5);
});
