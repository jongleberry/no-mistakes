const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "container image policy findings, advisories, and suppressions match the CLI",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const { check, analyzeProject } = require("../../index.js");
    const base = join(__dirname, "../../../../test-cases/rules/container-image-policy");
    const root = join(base, "fixture/main");
    const config = join(base, "configs/advise.yml");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const child = spawnSync(
      cli,
      ["check", "--root", root, "--config", config, "--include-suppressed", "--format", "json"],
      { encoding: "utf8" },
    );
    assert.equal(child.status, 1, child.stderr);
    const expected = JSON.parse(child.stdout);
    assert.ok(expected.rules.length > 0);
    assert.ok(expected.advisories.length > 0);
    assert.ok(expected.suppressed.length > 0);
    assert.deepEqual(await check({ root, config, includeSuppressed: true }), expected);
    const batch = await analyzeProject({
      root,
      config,
      reports: [{ type: "check", includeSuppressed: true }],
    });
    assert.deepEqual(batch.reports[0].result, expected);
  },
);
