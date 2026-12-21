const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "lint rule enforcement preserves CLI and async Node check parity",
  {
    skip: !addon?.endsWith(".node"),
  },
  async () => {
    const { check, analyzeProject } = require("../../index.js");
    const root = join(__dirname, "../../../../test-cases/rules/lint-rule-enforcement/fixture");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    for (const name of ["oxlint", "legacy", "biome", "comments"]) {
      const options = { root, config: join(root, name + ".yml") };
      const pending = check(options);
      assert.ok(pending instanceof Promise);
      const report = await pending;
      if (name === "oxlint") {
        const lintFindings = report.rules.filter(
          (finding) => finding.rule === "lint-rule-enforcement",
        );
        const bom = lintFindings.find(({ file }) => file === "src/bom.js");
        assert.equal(bom?.target, "no-var");
        assert.equal(bom?.import, ".oxlintrc.json");
      }
      const child = spawnSync(
        cli,
        ["check", "--root", root, "--config", options.config, "--format", "json"],
        { encoding: "utf8" },
      );
      assert.equal(child.status, 1, child.stderr);
      assert.deepEqual(JSON.parse(child.stdout), report);
      const batch = await analyzeProject({ ...options, reports: [{ type: "check" }] });
      assert.deepEqual(batch.reports[0].result, report);
    }
  },
);
