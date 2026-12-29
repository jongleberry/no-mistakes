import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";

const script = path.join(import.meta.dirname, "lychee-inputs.mts");
const fixture = path.resolve(import.meta.dirname, "../../test-cases/ci/lychee-inputs");
const fullPatterns = [
  "README.md",
  "docs/**/*.md",
  "plugins/*/skills/**/*.md",
  "packages/*/README.md",
  "crates/*/README.md",
  "AGENTS.md",
];

function selectedInputs(directory, event, extraArgs = []) {
  return execFileSync(process.execPath, [script, ...extraArgs], {
    cwd: directory,
    encoding: "utf8",
    env: { ...process.env, GITHUB_EVENT_NAME: event },
  })
    .split("\n")
    .filter(Boolean);
}

function gitFixture(context) {
  const directory = mkdtempSync(path.join(tmpdir(), "lychee-inputs-"));
  context.after(() => rmSync(directory, { recursive: true, force: true }));
  cpSync(fixture, directory, { recursive: true });
  const git = (...args) =>
    execFileSync(
      "git",
      [
        "-c",
        "user.name=Test Author",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgSign=false",
        "-C",
        directory,
        ...args,
      ],
      { stdio: "pipe" },
    );

  git("init", "-b", "main");
  return { directory, git };
}

test("PR link sources come from the merge checkout's changes", (context) => {
  const { directory, git } = gitFixture(context);
  git("add", "docs/unchanged.md", "docs/target.md", "docs/linker.md");
  git("commit", "-m", "Base documentation");
  git("switch", "-c", "feature");
  git("add", "src/change.txt");
  git("commit", "-m", "Change a source file");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), []);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), []);

  git("switch", "feature");
  git("add", "docs/changed [draft].md");
  git("commit", "-m", "Add a document");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), ["docs/changed [[]draft[]].md"]);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), []);

  git("switch", "feature");
  git("rm", "docs/changed [draft].md");
  git("commit", "-m", "Remove the document");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), []);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), fullPatterns);

  git("switch", "feature");
  git("mv", "docs/target.md", "docs/target-renamed.md");
  git("commit", "-m", "Rename linked page");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), ["docs/target-renamed.md"]);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), fullPatterns);

  git("switch", "feature");
  git("rm", "src/change.txt");
  git("commit", "-m", "Delete a non-doc file");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), []);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), fullPatterns);

  git("switch", "feature");
  git("add", ".lycheeignore");
  git("commit", "-m", "Change link-check config only");
  git("switch", "main");
  git("merge", "--no-ff", "feature");
  assert.deepEqual(selectedInputs(directory, "pull_request"), fullPatterns);
  assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), []);
});

for (const [patch, expected] of [
  ...Object.entries(JSON.parse(readFileSync(path.join(fixture, "scope.snap.json"), "utf8"))),
  ["unrelated-workflow.patch", []],
  ["lychee-args.patch", fullPatterns],
  ["lychee-step-args.patch", fullPatterns],
  ["lychee-direct-representation.patch", []],
]) {
  test(`PR link scope for ${patch}`, (context) => {
    const { directory, git } = gitFixture(context);
    git("add", ".github/workflows/ci.yml", "docs/unchanged.md");
    git("commit", "-m", "Base documentation workflow");
    git("switch", "-c", "feature");
    git("apply", "--index", patch);
    git("commit", "-m", "Edit documentation workflow");
    git("switch", "main");
    git("merge", "--no-ff", "feature");
    assert.deepEqual(selectedInputs(directory, "pull_request"), expected);
    assert.deepEqual(selectedInputs(directory, "pull_request", ["--offline"]), []);
  });
}

test("pushes and manual runs use the full documentation patterns", () => {
  for (const event of ["push", "workflow_dispatch"]) {
    assert.deepEqual(selectedInputs(fixture, event), fullPatterns);
    assert.deepEqual(selectedInputs(fixture, event, ["--offline"]), []);
  }
});
