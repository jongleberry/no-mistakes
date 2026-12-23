const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const fixtures = join(__dirname, "../../../../test-cases/rules/options-audit/fixture");

test(
  "check() rejects invalid configuration and returns target warnings",
  { skip: !addon?.endsWith(".node") },
  async () => {
    const cjs = require("../../index.js");
    const esm = await import("../../index.mjs");
    for (const api of [cjs, esm]) {
      const invalid = join(fixtures, "issue-8750");
      for (const [config, message] of [
        ["finite-right.yml", /options\.comparisons\[0\]\.right: no set is named `bb`/],
        ["naming-plural.yml", /options\.plural\.enabeld/],
        ["redundant-runner.yml", /migrationRunner requires detectRepeatedDefinitions/],
        ["duplicate-top.jsonc", /duplicate key `rules`/],
        ["vitest-project-glob.yml", /tests\.vitest\.projects\.unit\.include\[0\]/],
      ]) {
        await assert.rejects(api.check({ root: invalid, config: join(invalid, config) }), message);
      }
      const root = join(fixtures, "issue-8749");
      const report = await api.check({ root, config: join(root, "no-target.yml") });
      assert.deepEqual(report.rules, []);
      assert.equal(report.warnings.length, 1);
      assert.match(report.warnings[0], /rules\[0\] \(unique-exports\) has no target/);
      const targeted = await api.check({ root, config: join(root, "repository.yml") });
      assert.deepEqual(targeted.warnings, []);
    }
  },
);
