const assert = require("node:assert/strict");
const { promisify } = require("node:util");
const execute = promisify(require("node:child_process").execFile);
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");
const root = join(__dirname, "../../../test-cases/codebase-analysis/grebe-projects/fixture");
const seed = "start/seed.spec.ts";

for (const config of ["possible.yml", "unknown-name.yml", "consumer.yml"]) {
  test(`frameworkless Playwright setup consumers in ${config}`, { skip: !compiled }, async () => {
    const { testsPlan, testsImpact } = require("../index.js");
    const options = { root, config: join(root, config) };
    const literal = config === "consumer.yml";
    const { camelizeValue } = require("../planning-artifact-inputs");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    for (const [args, report] of [
      [["plan", "--changed-file"], await testsPlan({ ...options, changedFiles: [seed] })],
      [["impact"], await testsImpact({ ...options, entrypoints: [seed] })],
    ]) {
      const { stdout } = await execute(cli, [
        "tests",
        ...args,
        seed,
        "--root",
        root,
        "--config",
        config,
        "--format",
        "json",
      ]);
      assert.deepEqual(report, camelizeValue(JSON.parse(stdout)));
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

test("Playwright setup warnings follow the output scope", { skip: !compiled }, async () => {
  const { testsPlan } = require("../index.js");
  const options = { root, config: join(root, "possible.yml"), changedFiles: [seed] };
  const direct = await testsPlan({ ...options, includeGlob: ["start/**"] });
  assert.deepEqual(
    direct.selectedTests.map((test) => test.testFile),
    [seed],
  );
  assert.deepEqual(direct.warnings, []);
  const consumer = await testsPlan({ ...options, includeGlob: ["coast/**"] });
  assert.deepEqual(
    consumer.selectedTests.map((test) => test.testFile),
    ["coast/bay.spec.ts"],
  );
  assert.equal(consumer.warnings[0].file, seed);
});
