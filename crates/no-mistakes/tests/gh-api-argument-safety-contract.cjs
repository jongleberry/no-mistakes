const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { join, resolve } = require("node:path");
const { test } = require("node:test");
const { isolateGitEnvironment, nativeArtifacts } = require("./common/native-artifacts.cjs");

const fixtures = resolve(__dirname, "../../../test-cases/rules/gh-api-argument-safety");

test("CLI check and async N-API checkJson agree on gh-api-argument-safety fixtures", async (context) => {
  isolateGitEnvironment(context);
  const { cli, addon } = nativeArtifacts();
  const nativeModule = { exports: {} };
  process.dlopen(nativeModule, addon);

  for (const [relativeRoot, configRel, expectedExit] of [
    ["fixture/shell-and-workflows", "configs/default.yml", 1],
    ["fixture/shell-and-workflows", "configs/advise.yml", 1],
    ["fixture/shell-and-workflows", "configs/ignore.yml", 1],
    ["fixture/shell-and-workflows", "configs/include-bin.yml", 1],
    ["fixture/flags-and-manifests", "configs/default.yml", 1],
    ["fixture/flags-and-manifests", "configs/advise.yml", 1],
    ["fixture/flags-and-manifests", "configs/ignore.yml", 1],
    ["fixture/clean", "configs/default.yml", 0],
  ]) {
    const root = join(fixtures, relativeRoot);
    const configPath = join(fixtures, configRel);
    const args = ["check", "--root", root, "--config", configPath, "--format", "json", "--jobs", "1"];
    const cliResult = spawnSync(cli, args, { encoding: "utf8" });
    assert.ifError(cliResult.error);
    assert.equal(cliResult.status, expectedExit, `${relativeRoot} ${configRel}: ${cliResult.stderr}`);
    assert.equal(cliResult.stderr, "");
    const cliJson = JSON.parse(cliResult.stdout);

    const napiBuf = await nativeModule.exports.checkJson(
      Buffer.from(JSON.stringify({ root, config: configPath })),
    );
    const napiJson = JSON.parse(napiBuf.toString("utf8"));
    assert.deepEqual(napiJson.report, cliJson.report, `${relativeRoot} ${configRel}`);
    assert.equal(napiJson.exitCode, cliJson.exitCode, `${relativeRoot} ${configRel}`);
  }
});
