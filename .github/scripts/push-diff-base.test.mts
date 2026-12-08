import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { resolveDiffBase, selectPreviousRunBase } from "./push-diff-base.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const script = path.join(import.meta.dirname, "push-diff-base.mts");
const fixturesDir = path.join(import.meta.dirname, "fixtures", "push-diff-base");

function readFixture(name) {
  return JSON.parse(readFileSync(path.join(fixturesDir, name), "utf8"));
}

function runCli(args, cwd) {
  return spawnSync(process.execPath, [script, ...args], { encoding: "utf8", cwd });
}

function git(repo, args) {
  const result = spawnSync(
    "git",
    [
      "-C",
      repo,
      "-c",
      "commit.gpgsign=false",
      "-c",
      "user.email=test@example.com",
      "-c",
      "user.name=test",
      ...args,
    ],
    { encoding: "utf8" },
  );
  assert.equal(result.status, 0, `${args.join(" ")}\n${result.stderr}`);
  return result.stdout.trim();
}

test("selects the most recent successful push run from saved API fixtures", () => {
  assert.equal(
    selectPreviousRunBase(readFixture("previous-completed.json"), "300"),
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  );
  assert.equal(
    selectPreviousRunBase(readFixture("previous-skipped.json"), "400"),
    "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  );
  // A failed run may have failed before evaluating paths; keep looking back for success.
  assert.equal(
    selectPreviousRunBase(readFixture("previous-failed.json"), "300"),
    "1111111111111111111111111111111111111111",
  );
  assert.equal(selectPreviousRunBase(readFixture("no-previous-run.json"), "400"), "");
});

test("resolves skipped-commit base on shallow clone and falls back on non-ancestor or missing base", () => {
  const work = mkdtempSync(path.join(tmpdir(), "push-diff-base-"));
  try {
    const remote = path.join(work, "remote.git");
    const seed = path.join(work, "seed");
    const clone = path.join(work, "clone");

    git(work, ["init", "--bare", "-q", remote]);
    git(work, ["init", "-q", "-b", "main", seed]);
    git(seed, ["remote", "add", "origin", remote]);

    writeFileSync(path.join(seed, "a.txt"), "a\n");
    git(seed, ["add", "a.txt"]);
    git(seed, ["commit", "-qm", "commit A"]);
    const commitA = git(seed, ["rev-parse", "HEAD"]);

    writeFileSync(path.join(seed, "b.txt"), "b\n");
    git(seed, ["add", "b.txt"]);
    git(seed, ["commit", "-qm", "commit B"]);
    const commitB = git(seed, ["rev-parse", "HEAD"]);

    writeFileSync(path.join(seed, "c.txt"), "c\n");
    git(seed, ["add", "c.txt"]);
    git(seed, ["commit", "-qm", "commit C"]);
    const commitC = git(seed, ["rev-parse", "HEAD"]);
    git(seed, ["push", "-q", "origin", "main"]);

    // Unrelated commit simulating a force-push / rewritten history.
    git(seed, ["checkout", "-q", "--orphan", "rewritten"]);
    writeFileSync(path.join(seed, "x.txt"), "x\n");
    git(seed, ["add", "x.txt"]);
    git(seed, ["commit", "-qm", "commit X"]);
    const commitX = git(seed, ["rev-parse", "HEAD"]);
    git(seed, ["push", "-q", "origin", "rewritten"]);

    // Shallow clone matching actions/checkout fetch-depth: 2 (only C and B are local).
    git(work, ["clone", "-q", "--no-local", "--depth=2", "--branch", "main", remote, clone]);

    // 1. B was skipped; last successful run was A (outside depth=2). Must fetch A, deepen, and return A.
    const skippedPayload = readFixture("previous-skipped.json");
    skippedPayload.workflow_runs[0].head_sha = commitC;
    skippedPayload.workflow_runs[1].head_sha = commitB;
    skippedPayload.workflow_runs[3].head_sha = commitA;

    const resolved = resolveDiffBase({
      event: "push",
      head: commitC,
      currentRunId: "400",
      runsPayload: skippedPayload,
      cwd: clone,
    });
    assert.equal(resolved.baseSha, commitA);

    // 2. B failed; must skip B and resolve the earlier successful run at A.
    const failedPayload = readFixture("previous-failed.json");
    failedPayload.workflow_runs[0].head_sha = commitB;
    failedPayload.workflow_runs[1].head_sha = commitA;

    const afterFailure = resolveDiffBase({
      event: "push",
      head: commitC,
      currentRunId: "300",
      runsPayload: failedPayload,
      cwd: clone,
    });
    assert.equal(afterFailure.baseSha, commitA);

    // 3. Non-ancestor base (force push): must fall back to empty (full scope).
    const nonAncestorPayload = readFixture("previous-completed.json");
    nonAncestorPayload.workflow_runs[1].head_sha = commitX;

    const nonAncestor = resolveDiffBase({
      event: "push",
      head: commitC,
      currentRunId: "300",
      runsPayload: nonAncestorPayload,
      cwd: clone,
    });
    assert.equal(nonAncestor.baseSha, "");
    assert.match(nonAncestor.reason, /not an ancestor/);

    // 4. Unfetchable base SHA: must fall back to empty (full scope).
    const missingPayload = readFixture("previous-completed.json");
    missingPayload.workflow_runs[1].head_sha = "1234567890abcdef1234567890abcdef12345678";

    const missing = resolveDiffBase({
      event: "push",
      head: commitC,
      currentRunId: "300",
      runsPayload: missingPayload,
      cwd: clone,
    });
    assert.equal(missing.baseSha, "");
    assert.match(missing.reason, /could not be fetched/);

    // 5. No previous successful run: must fall back to empty (full scope).
    const none = resolveDiffBase({
      event: "push",
      head: commitC,
      currentRunId: "400",
      runsPayload: readFixture("no-previous-run.json"),
      cwd: clone,
    });
    assert.equal(none.baseSha, "");
    assert.match(none.reason, /no prior successful push run/);

    // 6. CLI: pull_request keeps its PR base unchanged without querying runs.
    const pr = runCli(["--event", "pull_request", "--head", commitC, "--pr-base", commitA], work);
    assert.equal(pr.status, 0, pr.stderr);
    assert.equal(pr.stdout.trim(), commitA);

    // 7. CLI: workflow_dispatch falls back to empty (full scope).
    const dispatch = runCli(["--event", "workflow_dispatch", "--head", commitC], work);
    assert.equal(dispatch.status, 0, dispatch.stderr);
    assert.equal(dispatch.stdout.trim(), "");

    // 8. CLI rejects test-only or unknown flags.
    assert.notEqual(runCli(["--runs-file", "x.json"], work).status, 0);
    assert.notEqual(runCli(["--select-runs", "x.json"], work).status, 0);
    assert.notEqual(runCli([], work).status, 0);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});

test("ref-keyed workflows do not use github.event.before directly and wire push-diff-base.mts", () => {
  const workflowsDir = path.join(root, ".github", "workflows");
  const files = readdirSync(workflowsDir).filter((f) => f.endsWith(".yml") || f.endsWith(".yaml"));
  let checkedRefKeyed = 0;

  for (const file of files) {
    const workflow = readWorkflow(path.join(workflowsDir, file));
    const triggers = workflow?.on;
    const hasPush =
      triggers === "push" ||
      (Array.isArray(triggers) && triggers.includes("push")) ||
      (triggers && typeof triggers === "object" && Object.hasOwn(triggers, "push"));
    const group = String(workflow?.concurrency?.group || "");
    if (!hasPush || !group.includes("github.ref") || group.includes("github.sha")) continue;

    for (const [jobName, job] of Object.entries(workflow.jobs || {})) {
      for (const step of job.steps || []) {
        const serialized = JSON.stringify({
          if: step.if,
          env: step.env,
          with: step.with,
          run: step.run,
        });
        assert.doesNotMatch(
          serialized,
          /github\.event\.before/,
          `${file} job ${jobName} step "${step.name}" must not use github.event.before directly`,
        );
      }
    }

    const changes = workflow.jobs?.changes;
    if (!changes) continue;
    checkedRefKeyed += 1;
    assert.equal(
      changes.permissions?.actions,
      "read",
      `${file} changes job must declare permissions.actions: read`,
    );
    const checkout = (changes.steps || []).find((s) =>
      String(s.uses || "").startsWith("actions/checkout@"),
    );
    assert.ok(checkout, `${file} changes job must check out the repository`);
    assert.notEqual(
      checkout.with?.["fetch-depth"],
      0,
      `${file} changes job must not use a full clone (fetch-depth: 0)`,
    );
    const resolver = (changes.steps || []).find((s) =>
      String(s.run || "").includes(".github/scripts/push-diff-base.mts"),
    );
    assert.ok(resolver, `${file} changes job must call push-diff-base.mts`);
    assert.match(
      String(resolver.run),
      new RegExp(`--workflow\\s+${file.replace(".", "\\.")}`),
      `${file} changes job must pass --workflow ${file}`,
    );
  }

  assert.ok(checkedRefKeyed >= 1, "expected at least one ref-keyed workflow to verify");

  const ci = readFileSync(path.join(workflowsDir, "ci.yml"), "utf8");
  assert.match(
    ci,
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
});

test("merge_group uses the queue base commit only when it is passed and an ancestor of the head", () => {
  const work = mkdtempSync(path.join(tmpdir(), "push-diff-base-mg-"));
  try {
    const repo = path.join(work, "repo");
    git(work, ["init", "-q", "-b", "main", repo]);
    writeFileSync(path.join(repo, "a.txt"), "a\n");
    git(repo, ["add", "a.txt"]);
    git(repo, ["commit", "-qm", "queue base"]);
    const base = git(repo, ["rev-parse", "HEAD"]);
    writeFileSync(path.join(repo, "b.txt"), "b\n");
    git(repo, ["add", "b.txt"]);
    git(repo, ["commit", "-qm", "merge group head"]);
    const head = git(repo, ["rev-parse", "HEAD"]);
    git(repo, ["checkout", "-q", "--orphan", "unrelated"]);
    writeFileSync(path.join(repo, "x.txt"), "x\n");
    git(repo, ["add", "x.txt"]);
    git(repo, ["commit", "-qm", "unrelated"]);
    const unrelated = git(repo, ["rev-parse", "HEAD"]);

    const resolve = (mergeGroupBase) =>
      resolveDiffBase({ event: "merge_group", head, mergeGroupBase, cwd: repo });
    assert.deepEqual(resolve(base), { baseSha: base, reason: "merge_group base" });
    assert.equal(resolve(undefined).baseSha, "", "callers that pass no queue base keep full scope");
    assert.equal(resolve("").baseSha, "");
    assert.match(resolve("").reason, /missing merge_group base/);
    assert.equal(resolve("0".repeat(40)).baseSha, "");
    assert.equal(resolve(unrelated).baseSha, "");
    assert.match(resolve(unrelated).reason, /not an ancestor/);

    const cli = runCli(
      ["--event", "merge_group", "--head", head, "--merge-group-base", base],
      repo,
    );
    assert.equal(cli.status, 0, cli.stderr);
    assert.equal(cli.stdout.trim(), base);
    const noBase = runCli(["--event", "merge_group", "--head", head], repo);
    assert.equal(noBase.stdout.trim(), "");
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
});
