import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { resolveDiffBase } from "./push-diff-base.mts";
import { readWorkflow } from "./workflow-contract.mts";

const root = path.resolve(import.meta.dirname, "../..");
const script = path.join(import.meta.dirname, "push-diff-base.mts");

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

test("only pull requests and merge groups supply a diff base", () => {
  const base = "a".repeat(40);
  for (const [event, expected] of [
    ["pull_request", base],
    ["push", ""],
    ["workflow_dispatch", ""],
  ]) {
    const result = runCli(["--event", event, "--pr-base", base], root);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `${expected}\n`);
  }
  assert.equal(resolveDiffBase({ event: "pull_request", prBase: "0".repeat(40) }).baseSha, "");
  const missing = runCli(["--event", "merge_group", "--merge-group-base", ""], root);
  assert.equal(missing.status, 0);
  assert.equal(missing.stdout, "\n");
  assert.match(missing.stderr, /missing merge_group base; falling back to full scope/);
  assert.notEqual(runCli(["--event", "push", "--workflow", "ci.yml"], root).status, 0);
  assert.notEqual(runCli([], root).status, 0);
});

test("Test CI and Benchmarks run full scope on push without querying earlier runs", (t) => {
  const work = mkdtempSync(path.join(tmpdir(), "full-push-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  for (const file of ["ci.yml", "benchmarks.yml"]) {
    const workflow = readWorkflow(path.join(root, ".github/workflows", file));
    const changes = workflow.jobs.changes;
    const resolver = changes.steps.find(({ id }) => id === "diff-base");
    assert.equal(resolver.env.PR_BASE_SHA, "${{ github.event.pull_request.base.sha }}");
    assert.doesNotMatch(JSON.stringify(changes), /github\.event\.before|GH_TOKEN|--current-run-id/);
    const output = path.join(work, file);
    const result = spawnSync("bash", ["-c", resolver.run], {
      cwd: root,
      encoding: "utf8",
      env: {
        ...process.env,
        GITHUB_EVENT_NAME: "push",
        GITHUB_OUTPUT: output,
        PR_BASE_SHA: "",
        HEAD_SHA: "a".repeat(40),
      },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(
      readFileSync(output, "utf8"),
      file === "ci.yml" ? "base-sha=\nrust-base-sha=\n" : "base-sha=\n",
    );
    const scopes =
      file === "ci.yml"
        ? [
            ["timeout-policy-browser-paths", "changed=true"],
            ["docs-only-paths", "docs-only=false"],
          ]
        : [["benchmark-paths", "changed=true\nscope=all"]];
    for (const [id, expected] of scopes) {
      const step = changes.steps.find((candidate) => candidate.id === id);
      assert.equal(step.env.BASE_SHA, "${{ steps.diff-base.outputs.base-sha }}");
      const destination = path.join(work, id);
      const selected = spawnSync("bash", ["-c", step.run], {
        cwd: root,
        encoding: "utf8",
        env: {
          ...process.env,
          GITHUB_EVENT_NAME: "push",
          GITHUB_OUTPUT: destination,
          BASE_SHA: "",
        },
      });
      assert.equal(selected.status, 0, selected.stderr);
      assert.equal(readFileSync(destination, "utf8").trim(), expected);
    }
  }
});

test("a shallow checkout can resolve a merge group base outside its fetch depth", () => {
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
    writeFileSync(path.join(seed, "c.txt"), "c\n");
    git(seed, ["add", "c.txt"]);
    git(seed, ["commit", "-qm", "commit C"]);
    const commitC = git(seed, ["rev-parse", "HEAD"]);
    git(seed, ["push", "-q", "origin", "main"]);

    // Shallow clone matching actions/checkout fetch-depth: 2 (only C and B are local).
    git(work, ["clone", "-q", "--no-local", "--depth=2", "--branch", "main", remote, clone]);

    const resolve = (mergeGroupBase) =>
      resolveDiffBase({ event: "merge_group", head: commitC, mergeGroupBase, cwd: clone });
    assert.equal(resolve(commitA).baseSha, commitA);
    assert.match(resolve("1".repeat(40)).reason, /could not be fetched/);
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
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
