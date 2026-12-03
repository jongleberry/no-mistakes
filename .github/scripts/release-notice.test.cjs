const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { mkdtempSync, readFileSync, readdirSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const test = require("node:test");
const { stageReleaseNotice } = require("./release-notice.cjs");

const root = resolve(__dirname, "../..");
const notice = readFileSync(join(root, "crates/no-mistakes-tree-sitter-dockerfile/LICENSE"), "utf8");

test("release assets and every native npm tarball contain the vendored notice", () => {
  const temp = mkdtempSync(join(tmpdir(), "native-notice-"));
  try {
    stageReleaseNotice(temp);
    assert.equal(readFileSync(join(temp, "LICENSE-tree-sitter-dockerfile"), "utf8"), notice);

    const packages = readdirSync(join(root, "packages"))
      .filter((name) => /^no-mistakes-(darwin|linux|win32)-/.test(name));
    assert.equal(packages.length, 4);
    for (const name of packages) {
      const result = JSON.parse(execFileSync("npm", ["pack", join(root, "packages", name), "--json", "--pack-destination", temp], { encoding: "utf8" }));
      const license = execFileSync("tar", ["-xOf", join(temp, result[0].filename), "package/LICENSE"], { encoding: "utf8" });
      assert.ok(license.includes(notice.trimEnd()), `${name} is missing the vendored notice`);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});

test("the release workflow stages and uploads the notice when the grammar is present", () => {
  const { cpSync, mkdirSync } = require("node:fs");
  const { delimiter } = require("node:path");
  const { readWorkflow } = require("./workflow-contract.cjs");
  const workflow = readWorkflow(join(root, ".github/workflows/release.yml"));
  const steps = workflow.jobs["publish-github-release"].steps;
  const stageIndex = steps.findIndex((entry) => entry.name === "Stage vendored license notice");
  const tokenIndex = steps.findIndex((entry) => entry.id === "release-app-token");
  const releaseIndex = steps.findIndex((entry) => entry.name === "Create GitHub release");
  assert.ok(stageIndex >= 0 && stageIndex < tokenIndex && tokenIndex < releaseIndex);
  assert.equal(steps[stageIndex].env?.GH_TOKEN, undefined);
  assert.equal(steps[releaseIndex].env.GH_TOKEN, "${{ steps.release-app-token.outputs.token }}");
  const temp = mkdtempSync(join(tmpdir(), "release-notice-workflow-"));
  try {
    const source = join(root, "crates/no-mistakes-tree-sitter-dockerfile");
    for (const [name, viewStatus, hasGrammar] of [["upload", "0", true], ["create", "1", true], ["legacy", "1", false]]) {
      const work = join(temp, name);
      mkdirSync(join(work, "crates"), { recursive: true });
      if (hasGrammar) cpSync(source, join(work, "crates/no-mistakes-tree-sitter-dockerfile"), { recursive: true });
      mkdirSync(join(work, ".github/scripts"), { recursive: true });
      cpSync(join(__dirname, "release-notice.cjs"), join(work, ".github/scripts/release-notice.cjs"));
      mkdirSync(join(work, "dist"));
      for (const target of ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-pc-windows-msvc"]) {
        const binary = `no-mistakes-v1.2.3-${target}${target.includes("windows") ? ".exe" : ""}`;
        for (const asset of [binary, `${binary}.sha256`, `no-mistakes-napi-v1.2.3-${target}.node`]) {
          cpSync(join(source, "LICENSE"), join(work, "dist", asset));
        }
      }
      const argsFile = join(work, "gh-args");
      const env = { ...process.env, PATH: `${join(__dirname, "fixtures/release-notice/bin")}${delimiter}${process.env.PATH}`, TEST_GH_ARGS: argsFile, TEST_GH_VIEW_STATUS: viewStatus };
      delete env.GH_TOKEN;
      execFileSync("bash", ["-euo", "pipefail", "-c", steps[stageIndex].run], { cwd: work, env });
      const script = steps[releaseIndex].run.replaceAll("${{ needs.prepare.outputs.version }}", "1.2.3");
      execFileSync("bash", ["-euo", "pipefail", "-c", script], { cwd: work, env });
      const args = readFileSync(argsFile, "utf8").trimEnd().split("\n");
      assert.deepEqual(args.slice(0, 3), ["release", name === "upload" ? "upload" : "create", "v1.2.3"]);
      assert.equal(args.includes("dist/LICENSE-tree-sitter-dockerfile"), hasGrammar);
      if (hasGrammar) assert.equal(readFileSync(join(work, "dist/LICENSE-tree-sitter-dockerfile"), "utf8"), notice);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
});

test("fresh releases reject a changed workflow before versioning and after rebasing", () => {
  const { spawnSync } = require("node:child_process");
  const { readWorkflow } = require("./workflow-contract.cjs");
  const workflow = readWorkflow(join(root, ".github/workflows/release.yml"));
  const step = workflow.jobs.prepare.steps.find((entry) => entry.id === "bump");
  assert.equal(step.env.RELEASE_WORKFLOW_SHA, "${{ github.workflow_sha }}");
  const run = step.run;
  const definition = run.match(/ensure_current_release_workflow\(\) \{[\s\S]*?\n\}/)?.[0];
  assert.ok(definition);
  const calls = [...run.matchAll(/^ensure_current_release_workflow$/gm)].map((match) => match.index);
  assert.equal(calls.length, 2);
  assert.ok(run.indexOf('if [ -n "$resume_version" ]') < run.indexOf("exit 0"));
  assert.ok(run.indexOf("exit 0") < calls[0]);
  assert.ok(calls[0] < run.indexOf("pnpm version"));
  assert.ok(run.indexOf("git pull --rebase") < calls[1]);
  assert.ok(calls[1] < run.indexOf("git tag -a"));
  for (const status of [0, 1]) {
    const script = `git() { [ "$*" = 'diff --quiet workflow-sha HEAD -- .github/workflows/release.yml' ] || return 42; return ${status}; }\n${definition}\nensure_current_release_workflow`;
    const result = spawnSync("bash", ["-c", script], { encoding: "utf8", env: { ...process.env, RELEASE_WORKFLOW_SHA: "workflow-sha" } });
    assert.equal(result.status, status, result.stderr);
  }
});
