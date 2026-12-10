const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const { join, resolve } = require("node:path");
const { test } = require("node:test");
const { isolateGitEnvironment, nativeArtifacts } = require("./common/native-artifacts.cjs");

const fixtures = resolve(__dirname, "../../../test-cases/rules");

test("the CLI and N-API preserve GitHub Actions diagnostics", async (context) => {
  isolateGitEnvironment(context);
  const { cli, addon } = nativeArtifacts();
  const nativeModule = { exports: {} };
  process.dlopen(nativeModule, addon);

  for (const [rule, relativeRoot, configRel] of [
    ["github-actions-action-input-policy", "fixture/violations", "configs/policy.yml"],
    ["github-actions-action-timeout-pair", "fixture/fail-step", null],
    ["github-actions-cache-key-policy", "fixture/broad-hash", "configs/broad-hash.yml"],
    ["github-actions-cache-setup-policy", "fixture/workflows", "configs/report.yml"],
    ["github-actions-checkout-credentials", "fixture/3304-uses", null],
    ["github-actions-composite-step-schema", "fixture/fail", null],
    ["github-actions-docker-host-ports", "fixture/fail", null],
    ["github-actions-download-integrity", "fixture/helpers", null],
    ["github-actions-env-policy", "fixture/violations", "configs/policy.yml"],
    ["github-actions-job-permissions", "fixture/fail", "configs/default.yml"],
    ["github-actions-job-timeouts", "fixture/step-sum", null],
    ["github-actions-local-action-checkout", "fixture/unit", "configs/default.yml"],
    ["github-actions-no-insta-snapshot-updates", "fixture/demo", "configs/enabled.yml"],
    ["github-actions-no-poll-wait-job", "fixture/report", "configs/report.yml"],
    ["github-actions-no-required-pr-path-filters", "fixture", "configs/default.yml"],
    ["github-actions-max-inline-script-lines", "fixture/boundary", "configs/three.yml"],
    ["github-actions-pinned-hash", "fixture/fail", null],
    ["github-actions-pr-diff-range", "fixture/report", "configs/report.yml"],
    ["github-actions-reusable-workflow-permissions", "fixture/main", "configs/default.yml"],
    ["github-actions-run-command-policy", "fixture/reported", "configs/policy.yml"],
    ["github-actions-runner-policy", "fixture/matrix-scalars", "configs/matrix-scalars.yml"],
    ["github-actions-script-expressions", "fixture/suppression", null],
    ["github-actions-step-timeouts", "fixture/missing", null],
    ["github-actions-test-timeout-literals", "fixture/fail", null],
    ["github-actions-vitest-project-selection", "fixture/fail", null],
    ["github-actions-workflow-script-paths", "fixture/reported", "configs/policy.yml"],
    ["shell-compatibility", "fixture", "fixture/check.yml"],
  ]) {
    const directory = join(fixtures, rule);
    const root = join(directory, relativeRoot);
    const expected = readFileSync(join(directory, "contract-output.snap"), "utf8");
    const args = ["check", "--root", root, "--format", "json", "--jobs", "1"];
    const napiRequest = { root };
    if (configRel) {
      const configPath = join(directory, configRel);
      args.push("--config", configPath);
      napiRequest.config = configPath;
    }
    const result = spawnSync(cli, args, {
      encoding: "utf8",
    });
    assert.ifError(result.error);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.stderr, "");
    assert.doesNotMatch(result.stdout, /^\s*::|##\[/mu, rule);
    assert.deepEqual(JSON.parse(result.stdout), JSON.parse(expected), rule);
    const report = await nativeModule.exports.checkJson(Buffer.from(JSON.stringify(napiRequest)));
    assert.equal(report.toString("utf8") + "\n", expected, rule);
  }
});
