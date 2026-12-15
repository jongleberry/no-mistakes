import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import { workflowJob } from "./workflow-contract.mts";
import evidence from "./fixtures/rust-build-deadlines.json" with { type: "json" };
const workflows = Object.fromEntries(
  ["ci", "release", "benchmarks"].map((name) => [
    name,
    readFileSync(path.join(import.meta.dirname, `../workflows/${name}.yml`), "utf8"),
  ]),
);
function seconds(value) {
  if (/^\d+$/.test(value)) return Number(value) * 60;
  const branches = value.match(/&& (\d+) \|\| (\d+)/);
  assert.ok(branches, `unsupported deadline: ${value}`);
  return Math.max(Number(branches[1]), Number(branches[2])) * 60;
}
const budget = (body) => seconds(body.match(/^\s+timeout-minutes: (.+)$/m)[1]);
const step = (body, name) => body.split(`      - name: ${name}\n`)[1].split(/\n      - /)[0];
for (const sample of evidence.censored) {
  test(`cold timeout reserve: ${sample.workflow}/${sample.job}`, () => {
    const body = workflowJob(workflows[sample.workflow], sample.job);
    const stepSeconds =
      sample.job === "quality-rust"
        ? Math.min(
            ...[
              "release warnings",
              "coverage warnings",
              "all-feature Clippy",
              "default-feature Clippy",
              "no-default test check",
              "PostgreSQL source identities",
            ].map((name) => budget(step(body, name))),
          )
        : budget(step(body, sample.step));
    assert.ok(stepSeconds >= sample.seconds * 1.25, `retain cold reserve for run ${sample.run}`);
    assert.ok(budget(body) >= stepSeconds + 300, "setup and artifact reserve must fit");
  });
}
test("measured CI exceptions remain finite and below the sum of their bounded steps", () => {
  for (const name of [
    "quality-rust",
    "packages",
    "linux-runtime",
    "native-api-tests",
    "native-api-tests-macos",
    "native-test-build",
    "native-rust-tests-macos",
    "rust-coverage-build",
    "rust-coverage-build-integration",
    "docs-tests",
    "bench",
  ]) {
    const body = workflowJob(name === "bench" ? workflows.benchmarks : workflows.ci, name);
    const jobSeconds = budget(body);
    const steps = body.split("    steps:\n")[1];
    const limits = [...steps.matchAll(/^        timeout-minutes: (.+)$/gm)].map((m) =>
      seconds(m[1]),
    );
    assert.ok(limits.length, name);
    assert.ok(Math.max(...limits) < jobSeconds, `${name}: steps need job headroom`);
    assert.ok(
      jobSeconds < limits.reduce((sum, value) => sum + value, 0),
      `${name}: preserve the step-sum bound`,
    );
    assert.ok(jobSeconds <= 90 * 60, `${name}: retain a finite build bound`);
  }
});
test("the generic repository cap is preserved with local measured exceptions", () => {
  const config = readFileSync(path.join(import.meta.dirname, "../../.no-mistakes.yml"), "utf8");
  assert.match(config, /rule: github-actions-job-timeouts[\s\S]*?maxMinutes: 30/);
  assert.match(config, /rule: github-actions-step-timeouts[\s\S]*?maxMinutes: 30/);
  const lines = [...workflows.ci.split("\n"), ...workflows.benchmarks.split("\n")];
  for (let i = 0; i < lines.length; i++) {
    if (
      !/no-mistakes-disable-next-line github-actions-(?:job|step)-timeouts(?:\s|$)/.test(lines[i])
    )
      continue;
    assert.match(lines[i], /#3514.*rust-build-deadlines.test.mts/);
    assert.match(lines[i + 1], /^  [a-z][a-z-]*:|^      - name:/);
  }
});

test("each quality matrix branch retains job headroom", () => {
  const body = workflowJob(workflows.ci, "quality-rust");
  for (const [lane, checks] of Object.entries({
    Clippy: [
      "all-feature Clippy",
      "default-feature Clippy",
      "no-default test check",
      "Check Rust formatting",
    ],
    validation: [
      "PostgreSQL source identities",
      "release warnings",
      "coverage warnings",
      "Install nextest",
    ],
  })) {
    for (const name of checks) {
      const check = step(body, name);
      assert.ok(check.includes(`matrix.name == '${lane}'`), name);
      assert.ok(budget(body) >= budget(check) + 300, name);
    }
  }
});
