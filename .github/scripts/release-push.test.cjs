const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { existsSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const { readWorkflow } = require("./workflow-contract.cjs");

const root = path.resolve(__dirname, "../..");
const workflow = readWorkflow(path.join(root, ".github/workflows/release.yml"));
const step = workflow.jobs.prepare.steps.find(({ id }) => id === "bump");
const commands = [
  "pnpm() { :; }",
  "cargo() { :; }",
  'node() { if [[ "$1" == -p ]]; then echo 1.2.3; fi; }',
  'git() { case "$1" in diff) [[ "$*" == "diff --quiet workflow-sha HEAD -- .github/workflows/release.yml" ]] ;; rev-parse) echo release-sha ;; push) printf "%s\\n" "$*" >&3; printf "%s\\n" "$TEST_PUSH_OUTPUT" >&2; return "$TEST_PUSH_STATUS" ;; esac; }',
  "export -f git",
  step.run.replace("${{ inputs.bump }}", "patch"),
].join("\n");

const rerun = /::error::main moved[^\n]*start a new Release workflow dispatch from main; do not rerun this run/;
const token = /::error::The release GitHub App could not push[^\n]*bypass actor on main[^\n]*branch protection/;
const existingTag = "!\trefs/tags/v1.2.3:refs/tags/v1.2.3\t[rejected] (already exists)";
const mainRejected = "!\tHEAD:refs/heads/main\t[rejected]";

for (const [name, status, output, diagnosis] of [
  ["success", 0, "Done"],
  ["main advanced", 1, `${mainRejected} (fetch first)`, rerun],
  ["main diverged", 1, `${mainRejected} (non-fast-forward)`, rerun],
  [
    "HTTP 403",
    128,
    "fatal: unable to access 'https://example.com/repo/': The requested URL returned error: 403",
    token,
  ],
  [
    "permission denied",
    128,
    "remote: Permission to example/repo.git denied to release-bot.",
    token,
  ],
  [
    "authentication failed",
    128,
    "fatal: Authentication failed for 'https://example.com/repo/'",
    token,
  ],
  [
    "GitHub branch protection",
    1,
    "remote: error: GH006: Protected branch update failed for refs/heads/main.\nremote: error: Changes must be made through a pull request.",
    token,
  ],
  [
    "repository ruleset",
    1,
    "remote: error: GH013: Repository rule violations found for refs/heads/main.        \nremote: - Changes must be made through a pull request.",
    token,
  ],
  [
    "protected branch hook",
    1,
    "!\tHEAD:refs/heads/main\t[remote rejected] (protected branch hook declined)",
    token,
  ],
  ["fetch first outside main", 1, "!\tHEAD:refs/heads/other\t[rejected] (fetch first)"],
  [
    "tag already exists",
    1,
    `!\tHEAD:refs/heads/main\t[rejected] (atomic push failed)\n${existingTag}`,
  ],
  [
    "network failure",
    128,
    "fatal: unable to access 'https://example.com/repo/': Could not resolve host: example.com",
  ],
]) {
  test(`prepare release commit reports ${name}`, (t) => {
    const directory = mkdtempSync(path.join(os.tmpdir(), "release-push-"));
    t.after(() => rmSync(directory, { recursive: true, force: true }));
    const githubOutput = path.join(directory, "output");
    const result = spawnSync("bash", ["-e", "-o", "pipefail", "-c", commands], {
      cwd: root,
      encoding: "utf8",
      env: {
        ...process.env,
        RESUME_VERSION: "",
        RELEASE_WORKFLOW_SHA: "workflow-sha",
        GITHUB_OUTPUT: githubOutput,
        TEST_PUSH_STATUS: String(status),
        TEST_PUSH_OUTPUT: output,
      },
      stdio: ["ignore", "pipe", "pipe", "pipe"],
      timeout: 5000,
    });

    assert.ifError(result.error);
    assert.ok(`${result.stdout}${result.stderr}`.includes(output), result.stderr);
    if (diagnosis) assert.match(result.stderr, diagnosis);
    else assert.doesNotMatch(result.stderr, /::error::/);
    assert.equal(result.status, status, result.stderr);
    assert.equal(result.output[3], "push --atomic --porcelain origin HEAD:main v1.2.3\n");
    if (status === 0)
      assert.equal(readFileSync(githubOutput, "utf8"), "release-sha=release-sha\nversion=1.2.3\n");
    else assert.equal(existsSync(githubOutput), false);
  });
}


test("release push rejects legacy and mismatched workflows before pushing", () => {
  for (const [sha, diffStatus] of [[undefined, 0], ["workflow-sha", 1]]) {
    const env = { ...process.env, TEST_DIFF_STATUS: String(diffStatus) };
    delete env.RELEASE_WORKFLOW_SHA;
    if (sha) env.RELEASE_WORKFLOW_SHA = sha;
    const result = spawnSync("bash", ["-c", `
      git() { case "$1" in diff) [[ "$*" == "diff --quiet workflow-sha HEAD -- .github/workflows/release.yml" ]] || return 42; return "$TEST_DIFF_STATUS" ;; push) echo pushed >&3 ;; esac; }
      export -f git
      bash .github/scripts/release-push.sh 1.2.3
    `], { cwd: root, encoding: "utf8", env, stdio: ["ignore", "pipe", "pipe", "pipe"] });
    assert.ifError(result.error);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.output[3], "");
    assert.match(result.stderr, sha ? /release workflow changed/ : /release workflow revision is missing/);
    assert.match(result.stderr, /green Consumer check, then start a new Release workflow dispatch from main; do not rerun this run/);
  }
});

test("preparation stops before tagging when the workflow changes during rebase", () => {
  const commands = [
    "pnpm() { :; }",
    "cargo() { :; }",
    'node() { if [[ "$1" == -p ]]; then echo 1.2.3; fi; }',
    `git() {
      case "$1" in
        diff) printf 'diff\n' >&3; [[ "\${REBASED:-0}" == 0 ]] ;;
        pull) printf 'pull\n' >&3; REBASED=1 ;;
        tag|push) printf '%s\n' "$1" >&3 ;;
        rev-parse) echo release-sha ;;
      esac
    }`,
    "export -f git",
    step.run.replace("${{ inputs.bump }}", "patch"),
  ].join("\n");
  const result = spawnSync("bash", ["-e", "-o", "pipefail", "-c", commands], {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, RESUME_VERSION: "", RELEASE_WORKFLOW_SHA: "workflow-sha" },
    stdio: ["ignore", "pipe", "pipe", "pipe"],
  });
  assert.ifError(result.error);
  assert.equal(result.status, 1, result.stderr);
  assert.equal(result.output[3], "diff\npull\ndiff\n");
  assert.match(result.stderr, /release workflow changed/);
  assert.match(result.stderr, /green Consumer check, then start a new Release workflow dispatch from main; do not rerun this run/);
});


test("preparation rejects a stale workflow before versioning or git mutations", () => {
  const commands = [
    'pnpm() { echo pnpm >&3; }',
    'cargo() { echo cargo >&3; }',
    'node() { echo node >&3; }',
    'git() { printf "%s\\n" "$1" >&3; if [[ "$1" == diff ]]; then return 1; fi; }',
    'export -f git',
    step.run.replace("${{ inputs.bump }}", "patch"),
  ].join("\n");
  const result = spawnSync("bash", ["-e", "-o", "pipefail", "-c", commands], {
    cwd: root,
    encoding: "utf8",
    env: { ...process.env, RESUME_VERSION: "", RELEASE_WORKFLOW_SHA: "workflow-sha" },
    stdio: ["ignore", "pipe", "pipe", "pipe"],
  });
  assert.ifError(result.error);
  assert.equal(result.status, 1, result.stderr);
  assert.equal(result.output[3], "diff\n");
  assert.match(result.stderr, /release workflow changed/);
});
