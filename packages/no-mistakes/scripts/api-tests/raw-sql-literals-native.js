const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const base = join(__dirname, "../../../../test-cases/rules/postgres-sql-statement-policy");
const ordinary = ["src/queries.ts"];

for (const [config, files, incompleteCount] of [
  ["off", [], 0],
  ["on", ["e2e/users.spec.ts", ...ordinary], 0],
  ["unloadable-off", [], 1],
  ["unloadable-on", ["e2e/users.spec.ts", ...ordinary], 1],
]) {
  test(
    `async check() reports raw SQL literals with Playwright collection: ${config}`,
    { skip: !addon?.endsWith(".node") },
    async () => {
      const { check } = require("../../index.js");
      const report = await check({
        root: join(base, "fixture/issue-8496-playwright"),
        config: join(base, `configs/issue-8496-playwright-${config}.yml`),
      });
      assert.deepEqual(
        report.rules.map((row) => row.file),
        files,
      );
      assert.equal(report.incomplete?.length ?? 0, incompleteCount);
    },
  );
}
