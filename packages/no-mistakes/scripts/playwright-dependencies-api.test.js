const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../test-cases/codebase-analysis/grebe-projects/fixture");
const seed = "start/seed.spec.ts";

for (const config of ["possible.yml", "unknown-name.yml", "consumer.yml"]) {
  test(`frameworkless Playwright setup consumers in ${config}`, { skip: !compiled }, async () => {
    const { testsPlan, testsImpact } = require("../index.js");
    const options = { root, config: join(root, config) };
    const literal = config === "consumer.yml";
    for (const report of [
      await testsPlan({ ...options, changedFiles: [seed] }),
      await testsImpact({ ...options, entrypoints: [seed] }),
    ]) {
      assert.deepEqual(
        report.selectedTests.map(({ testFile, confidence }) => [testFile, confidence]),
        [
          ["coast/bay.spec.ts", literal ? "high" : "low"],
          [seed, "high"],
        ],
      );
      assert.deepEqual(report.selectedTests[0].reasons[0].via, [
        literal ? "playwright-project-dependency" : "possible-playwright-project-dependency",
      ]);
      assert.deepEqual(
        report.warnings.map(({ type, file }) => [type, file]),
        literal ? [] : [["playwright-project-dependency-unresolved", seed]],
      );
    }
  });
}
