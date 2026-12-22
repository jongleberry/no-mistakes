const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { cp, mkdtemp, realpath, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const { normalizeCheckFailurePaths } = require("../check-policy-test-helpers");

async function assertNativeCheckParity({
  addon,
  fixtureRelativeDir,
  configName,
  tempPrefix,
  staticProjects = false,
  prepare,
  verify,
}) {
  const cjs = require("../../index.js");
  const esm = await import("../../index.mjs");
  assert.equal(esm.check, cjs.check);
  assert.equal(esm.analyzeProject, cjs.analyzeProject);
  const directory = await mkdtemp(join(tmpdir(), tempPrefix));
  const project = join(directory, "project");
  const originalPath = process.env.PATH;
  try {
    // The isolated Vitest fork and its CLI child must see the same project facts.
    if (staticProjects) process.env.PATH = "";
    await cp(join(__dirname, fixtureRelativeDir), project, { recursive: true });
    const root = await realpath(project);
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const options = { root, config: join(root, `${configName}.yml`) };
    await prepare?.(root);
    const pending = cjs.check(options);
    assert.ok(pending instanceof Promise);
    const report = await pending;
    const request = { ...options, reports: [{ type: "check" }] };
    assert.deepEqual(
      normalizeCheckFailurePaths((await esm.analyzeProject(request)).reports[0].result),
      normalizeCheckFailurePaths(report),
    );
    const child = spawnSync(
      cli,
      ["check", "--root", root, "--config", options.config, "--format", "json"],
      { encoding: "utf8" },
    );
    assert.equal(child.error, undefined);
    const hasFailures = await verify(report, root, cli);
    assert.equal(child.status, hasFailures ? 1 : 0, child.stderr);
    assert.deepEqual(
      normalizeCheckFailurePaths(JSON.parse(child.stdout)),
      normalizeCheckFailurePaths(report),
    );
  } finally {
    if (staticProjects) {
      if (originalPath === undefined) delete process.env.PATH;
      else process.env.PATH = originalPath;
    }
    await rm(directory, { recursive: true, force: true });
  }
}

function hasBlockingIncomplete(report) {
  return Boolean(report.incomplete?.some((entry) => entry.consumer !== "dotnet-test-filter"));
}

module.exports = { assertNativeCheckParity, hasBlockingIncomplete };
