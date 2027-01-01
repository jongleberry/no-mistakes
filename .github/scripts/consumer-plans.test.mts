import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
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
  assert.match(summary, /lost 6: b, c, d, e, f, g\. Restore selection/);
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
  assert.deepEqual(steps.at(-1).env, { PLAN_RELEASE_TOKEN: "${{ github.token }}" });
  assert.equal(
    jobs.outside.steps.some((step) => step.env?.PLAN_RELEASE_TOKEN),
    false,
  );
  assert.match(steps.at(-1).run, /consumer-plans\.mts/);
  for (const repo of ["vouchington/vouchington", "funraiseme/funraise.me"]) {
    assert.ok(
      steps.some(
        (step) => step.with?.repository === repo && step.with.path === "consumers/" + repo,
      ),
    );
    const files = new Set(cases.filter((c) => c.repo === repo).map((c) => c.file));
    const limit = repo === "vouchington/vouchington" ? 7 : 6;
    assert.ok(files.size >= 4 && files.size <= limit);
  }
});

test("only release metadata receives the token and both downloads retry transient failures once", (t) => {
  const old = process.env.PLAN_RELEASE_TOKEN;
  process.env.PLAN_RELEASE_TOKEN = "test-token";
  t.after(() => {
    if (old === undefined) delete process.env.PLAN_RELEASE_TOKEN;
    else process.env.PLAN_RELEASE_TOKEN = old;
    t.mock.restoreAll();
    syncBuiltinESMExports();
  });
  const bytes = readFileSync(join(import.meta.dirname, "fixtures/outside-check/cli.sh"));
  const asset = {
    name: "no-mistakes-v1-x86_64-unknown-linux-gnu",
    browser_download_url: "https://github.com/example/download",
    digest: "sha256:" + createHash("sha256").update(bytes).digest("hex"),
  };
  const spawn = t.mock.method(childProcess, "spawnSync", (command, args, options) => {
    assert.equal(process.env.PLAN_RELEASE_TOKEN, undefined);
    if (command !== "curl") return report([]);
    assert.ok(!args.join(" ").includes("test-token"));
    assert.equal(args[args.indexOf("--retry") + 1], "1");
    assert.ok(args.includes("--retry-connrefused"));
    assert.ok(!args.includes("--retry-all-errors"));
    const output = args[args.indexOf("-o") + 1];
    if (args.at(-1) === asset.browser_download_url) {
      assert.equal(options.input, undefined);
      assert.ok(!args.includes("--header"));
      assert.ok(!args.includes("--max-redirs"));
      writeFileSync(output, bytes);
    } else {
      assert.equal(new URL(args.at(-1)).origin, "https://api.github.com");
      assert.equal(args[args.indexOf("--max-redirs") + 1], "0");
      assert.equal(args[args.indexOf("--header") + 1], "@-");
      assert.equal(options.input, "Authorization: Bearer test-token\n");
      writeFileSync(output, JSON.stringify({ tag_name: "v1", assets: [asset] }));
    }
    return { status: 0 };
  });
  syncBuiltinESMExports();
  t.mock.method(console, "log", () => {});
  assert.equal(main(["candidate", import.meta.dirname], [row]), 0);
  assert.equal(spawn.mock.callCount(), 4);
});
