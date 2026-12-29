import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import {
  codeFence,
  escapeWorkflowCommandData,
  reportPullRequest,
  runReport,
} from "./release-note-report.mts";
import { readWorkflow } from "./workflow-contract.mts";

const SCRIPT = join(import.meta.dirname, "release-note-report.mts");
const FIXTURES = join(import.meta.dirname, "fixtures/release-note-report");
const WORKFLOW = join(import.meta.dirname, "../workflows/release-note-report.yml");

const fixturePath = (name: string) => join(FIXTURES, name);

function summaryFile(t) {
  const dir = mkdtempSync(join(tmpdir(), "release-note-report-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return join(dir, "summary.md");
}

function runCli(args: string[], env: Record<string, string | undefined> = {}) {
  const childEnv: Record<string, string | undefined> = { ...process.env, ...env };
  for (const [key, value] of Object.entries(childEnv)) {
    if (value === undefined) delete childEnv[key];
  }
  return spawnSync(process.execPath, [SCRIPT, ...args], {
    encoding: "utf8",
    env: childEnv as NodeJS.ProcessEnv,
  });
}

test("warns without failing on invalid category, missing section, or null body", (t) => {
  const cases = [
    ["invalid-category.json", 'PR #401: unknown "Section: fixes"'],
    ["missing-section.json", 'PR #402: no "## Release note" section'],
    ["null-body.json", 'PR #403: no "## Release note" section'],
    ["bot-invalid-section.json", 'PR #408: unknown "Section: fixes"'],
    ["eslint-relative-link.json", "PR #411: use a full URL for the link to docs/rules/a.md"],
  ] as const;

  for (const [name, expected] of cases) {
    const summary = summaryFile(t);
    const result = runReport(fixturePath(name), { summaryPath: summary });
    assert.equal(result.ok, false, name);
    assert.ok(result.out.startsWith("::warning title=Release note::"), result.out);
    assert.ok(result.out.includes(expected), result.out);
    assert.ok(result.out.includes("Edit the pull request description"), result.out);
    const written = readFileSync(summary, "utf8");
    assert.ok(written.includes("### Release note warning"), written);
    assert.ok(written.includes("CONTRIBUTING.md#release-notes"), written);

    const cli = runCli([], {
      GITHUB_EVENT_PATH: fixturePath(name),
      GITHUB_STEP_SUMMARY: summary,
    });
    assert.equal(cli.status, 0, `${name}: ${cli.stderr}`);
    assert.equal(cli.stderr, "", name);
    assert.equal(cli.stdout, result.out, name);
  }
});

test("reports valid descriptions and bots without a section as ok", (t) => {
  const cases = [
    ["valid-entry.json", "PR #404: release note is valid (1 entry)\n"],
    ["valid-multiple.json", "PR #405: release note is valid (2 entries)\n"],
    ["valid-none.json", "PR #406: release note is valid (None)\n"],
    [
      "bot-without-section.json",
      'PR #407: bot pull request without a "## Release note" section (counted as None)\n',
    ],
  ] as const;

  for (const [name, expected] of cases) {
    const summary = summaryFile(t);
    const cli = runCli([], {
      GITHUB_EVENT_PATH: fixturePath(name),
      GITHUB_STEP_SUMMARY: summary,
    });
    assert.equal(cli.status, 0, `${name}: ${cli.stderr}`);
    assert.equal(cli.stderr, "", name);
    assert.equal(cli.stdout, expected, name);
    assert.ok(!cli.stdout.includes("::warning::"), cli.stdout);
    assert.ok(readFileSync(summary, "utf8").length > 0, name);
  }
});

test("accepts an event payload without a numeric PR number or summary file", () => {
  const result = reportPullRequest({ pull_request: { body: "## Release note\nNone." } });
  assert.equal(result.ok, true);
  assert.equal(result.out, "PR: release note is valid (None)\n");

  const direct = runReport(fixturePath("valid-none.json"));
  assert.equal(direct.ok, true);
});

test("escapes untrusted PR text in workflow commands and markdown fences", (t) => {
  assert.equal(escapeWorkflowCommandData("100%\r\n::error::x"), "100%25%0D%0A::error::x");
  assert.equal(codeFence("plain"), "```");
  assert.equal(codeFence("has ``` inside"), "````");

  const injected = runReport(fixturePath("untrusted-command-injection.json"));
  assert.equal(injected.ok, false);
  assert.equal(injected.out.trimEnd().split("\n").length, 1);
  assert.ok(injected.out.includes("bad%250A::error::pwned"), injected.out);

  const summary = summaryFile(t);
  const backticks = runReport(fixturePath("untrusted-backticks.json"), { summaryPath: summary });
  assert.equal(backticks.ok, false);
  assert.equal(backticks.out.trimEnd().split("\n").length, 1);
  assert.ok(backticks.out.includes('section: ```foo'), backticks.out);
  assert.ok(!backticks.out.includes("::error::injected"), backticks.out);
  const written = readFileSync(summary, "utf8");
  assert.ok(written.includes("````text\n"), written);
});

test("accepts an explicit event path argument and fails on missing event payload", () => {
  const explicit = runCli([fixturePath("valid-entry.json")], {
    GITHUB_EVENT_PATH: undefined,
    GITHUB_STEP_SUMMARY: undefined,
  });
  assert.equal(explicit.status, 0, explicit.stderr);
  assert.equal(explicit.stdout, "PR #404: release note is valid (1 entry)\n");

  const missingArg = runCli([], {
    GITHUB_EVENT_PATH: undefined,
    GITHUB_STEP_SUMMARY: undefined,
  });
  assert.equal(missingArg.status, 1);
  assert.match(missingArg.stderr, /^usage: release-note-report\.mts/);

  const missingPr = runCli([], {
    GITHUB_EVENT_PATH: fixturePath("missing-pr.json"),
    GITHUB_STEP_SUMMARY: undefined,
  });
  assert.equal(missingPr.status, 1);
  assert.match(missingPr.stderr, /no pull_request object/);
});

test("workflow checks out only the base branch with read-only permissions and reruns on edit", () => {
  const workflow = readWorkflow(WORKFLOW);
  const trigger = workflow.on.pull_request_target;
  assert.ok(trigger, "expected pull_request_target trigger");
  assert.deepEqual(trigger.types, ["opened", "reopened", "synchronize", "edited"]);
  assert.equal(trigger.paths, undefined);
  assert.equal(trigger.branches, undefined);
  assert.ok(!trigger.types.includes("ready_for_review"));

  assert.equal(workflow.concurrency["cancel-in-progress"], true);
  assert.ok(String(workflow.concurrency.group).includes("github.event.pull_request.number"));

  assert.deepEqual(workflow.permissions, {});
  const job = workflow.jobs.report;
  assert.ok(job, "expected report job");
  assert.deepEqual(job.permissions, { contents: "read" });
  assert.equal(job["runs-on"], "ubuntu-slim");

  assert.ok(Array.isArray(job.steps) && job.steps.length > 0);
  const stepTimeouts = job.steps.map((step) => step["timeout-minutes"]);
  assert.ok(stepTimeouts.every((timeout) => typeof timeout === "number" && timeout > 0));
  const maxStep = Math.max(...stepTimeouts);
  const sumSteps = stepTimeouts.reduce((a, b) => a + b, 0);
  assert.ok(job["timeout-minutes"] <= 30);
  assert.ok(job["timeout-minutes"] >= maxStep);
  assert.ok(job["timeout-minutes"] < sumSteps);

  const checkout = job.steps.find((step) => step.uses?.startsWith("actions/checkout@"));
  assert.ok(checkout, "expected checkout step");
  assert.match(checkout.uses, /^actions\/checkout@[0-9a-f]{40}$/);
  assert.equal(checkout.with?.["persist-credentials"], false);
  assert.equal(checkout.with?.ref, undefined);

  const report = job.steps.find((step) => step.name === "Report release note");
  assert.ok(report, "expected report step");
  assert.equal(report.run, "node .github/scripts/release-note-report.mts");
  assert.ok(!String(report.run).includes("${{"));
  assert.equal(report.env, undefined);
});
