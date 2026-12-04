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

  for (const [rule, scenario] of [
    ["github-actions-download-integrity", "helpers"],
    ["github-actions-script-expressions", "suppression"],
  ]) {
    const directory = join(fixtures, rule);
    const root = join(directory, "fixture", scenario);
    const expected = readFileSync(join(directory, "contract-output.snap"), "utf8");
    const result = spawnSync(cli, ["check", "--root", root, "--format", "json", "--jobs", "1"], {
      encoding: "utf8",
    });
    assert.ifError(result.error);
    assert.equal(result.status, 1, result.stderr);
    assert.equal(result.stderr, "");
    assert.equal(result.stdout, expected, rule);
    const report = await nativeModule.exports.checkJson(Buffer.from(JSON.stringify({ root })));
    assert.equal(report.toString("utf8") + "\n", expected, rule);
  }
});
