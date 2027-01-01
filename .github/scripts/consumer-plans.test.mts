import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { main } from "./consumer-plans.mts";
import cases from "./consumer-plans.json" with { type: "json" };
import { readWorkflow } from "./workflow-contract.mts";

const row = { ...cases[0], repo: ".", file: "consumer-plans.test.mts" };
function report(files: string[], fallback = false) {
  return {
    status: 0,
    stdout: JSON.stringify({
      selected_tests: files.map((test_file) => ({ test_file })),
      fallback_triggered: fallback,
      fallback_reason: fallback ? "unknown config" : null,
    }),
  };
}

function run(t, results, input = row) {
  const dir = mkdtempSync(join(tmpdir(), "plan-test-"));
  const old = process.env.GITHUB_STEP_SUMMARY;
  process.env.GITHUB_STEP_SUMMARY = join(dir, "summary");
  t.after(() => {
    if (old === undefined) delete process.env.GITHUB_STEP_SUMMARY;
    else process.env.GITHUB_STEP_SUMMARY = old;
    rmSync(dir, { recursive: true, force: true });
    t.mock.restoreAll();
    syncBuiltinESMExports();
  });
  const spawn = t.mock.method(childProcess, "spawnSync", () => results.shift());
  syncBuiltinESMExports();
  t.mock.method(console, "log", () => {});
  const status = main(["candidate", import.meta.dirname, "release"], [input]);
  for (const {
    arguments: [, args],
  } of spawn.mock.calls) {
    assert.deepEqual(args.slice(0, 9), [
      "tests",
      "plan",
      input.runner,
      "--root",
      ".",
      "--changed-file",
      input.file,
      "--full-suite-threshold",
      "off",
    ]);
  }
  assert.equal(results.length, 0);
  return { status, summary: readFileSync(process.env.GITHUB_STEP_SUMMARY, "utf8") };
}

test("fails on a repeated fallback and compares named tests even then", (t) => {
  const { status, summary } = run(t, [
    report(["a", "b", "c", "d", "e", "f", "g"], true),
    report(["a"], true),
  ]);
  assert.equal(status, 1);
  assert.match(
    summary,
    /vitest consumer-plans.test.mts .*unexpected full suite \(unknown config\).*Fix the planner/,
  );
  assert.match(summary, /lost 6: b, c, d, e, f\. Restore selection/);
});

test("allows additions and reviewed losses on an expected fallback", (t) => {
  assert.equal(
    run(t, [report(["a"]), report(["b"], true)], {
      ...row,
      fullSuite: true,
      acceptedLosses: { a: "obsolete test" },
    }).status,
    0,
  );
});

test("an empty reason cannot excuse a lost test", (t) => {
  assert.match(
    run(t, [report(["a"]), report([])], { ...row, acceptedLosses: { a: " " } }).summary,
    /Give each accepted loss a reason/,
  );
});

test("a removed input fails before invoking either CLI", (t) => {
  const result = run(t, [], { ...row, file: "gone.ts" });
  assert.equal(result.status, 1);
  assert.match(result.summary, /gone.ts ERROR Missing changed file.*Replace/);
});

for (const [label, failure, message] of [
  ["release", { error: new Error("missing executable") }, /missing executable/],
  ["exit", { status: 2, stderr: "bad config" }, /CLI failed \(2\): bad config/],
  ["shape", { status: 0, stdout: "{}" }, /Invalid plan/],
  ["test", report([""]), /Invalid test file/],
]) {
  test(`rejects CLI failure: ${label}`, (t) => {
    const result = run(t, label === "release" ? [failure] : [report([]), failure]);
    assert.equal(result.status, 1);
    assert.match(result.summary, message);
  });
}

test("the blocking job checks out both case repositories and uses the built CLI without services", () => {
  const { jobs, on } = readWorkflow(join(import.meta.dirname, "../workflows/consumer-check.yml"));
  assert.deepEqual(Object.keys(on).sort(), ["push", "workflow_dispatch"]);
  assert.equal(jobs.plans.needs, "build");
  assert.equal(jobs.plans.services, undefined);
  assert.ok(jobs.summary.needs.includes("plans"));
  assert.match(jobs.summary.steps[0].run, /PLANS_RESULT" != success/);
  const steps = jobs.plans.steps;
  assert.ok(steps.some((step) => step.with?.name === "consumer-check-cli"));
  assert.match(steps.at(-1).run, /consumer-plans\.mts/);
  for (const repo of ["vouchington/vouchington", "funraiseme/funraise.me"]) {
    assert.ok(
      steps.some(
        (step) => step.with?.repository === repo && step.with.path === "consumers/" + repo,
      ),
    );
    const files = new Set(cases.filter((c) => c.repo === repo).map((c) => c.file));
    assert.ok(files.size >= 4 && files.size <= 6);
  }
});
