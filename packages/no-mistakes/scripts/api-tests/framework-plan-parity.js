const assert = require("node:assert/strict");
const { execFile } = require("node:child_process");
const { dirname, join } = require("node:path");
const { promisify } = require("node:util");
const test = globalThis.test || require("node:test").test;

const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addonPath?.endsWith(".node");
const repository = join(__dirname, "../../../..");
const execute = promisify(execFile);

test(
  "Swift extension helpers keep their selection paths and target",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../../index.js");
    const helpers = ["Factories", "ClassFactory", "Values"];
    const names = [
      ...helpers,
      "Annotated",
      "Qualified",
      "Unknown",
      "Parsing",
      "Mixed",
      "Shadow",
      "RemoteAlias",
      "Discarded",
    ];
    const changedFiles = names.map((name) => `clock/Tests/QuartzChecks/${name}.swift`);
    const plan = await testsPlan({
      fullSuiteThreshold: "off",
      root: join(repository, "fixtures/test-plan/native-support-methods"),
      framework: "swift",
      changedFiles,
    });
    for (const [index, file] of changedFiles.entries()) {
      const selected = plan.selectedTests.find(({ testFile }) => testFile === file);
      assert.ok(selected, file);
      assert.equal(selected.kind, helpers.includes(names[index]) ? "support" : undefined, file);
      assert.ok(
        selected.reasons.some(({ path }) => path.length === 1 && path[0] === file),
        file,
      );
      assert.deepEqual(
        selected.targets.map(({ project }) => project),
        ["QuartzChecks"],
      );
    }
  },
);

test("Swift class candidates retain inherited Void aliases", { skip: !compiled }, async () => {
  const { testsPlan } = require("../../index.js");
  const changedFiles = [
    "App/Tests/AppTests/Inherited.swift",
    "App/Tests/AppTests/Qualified.swift",
    "Plain/Tests/PlainTests/Ordinary.swift",
  ];
  const plan = await testsPlan({
    fullSuiteThreshold: "off",
    root: join(repository, "fixtures/test-plan/swift-inherited-alias"),
    framework: "swift",
    changedFiles,
  });
  const direct = plan.selectedTests.filter(({ testFile }) => changedFiles.includes(testFile));
  assert.deepEqual(
    direct.map(({ testFile }) => testFile),
    changedFiles,
  );
  assert.deepEqual(
    direct.filter(({ kind }) => kind !== "support").map(({ testFile }) => testFile),
    [changedFiles[0]],
  );
  assert.equal(direct[0].targets[0].project, "AppTests");
});

test(
  "runtime plans select configured files through the shared graph",
  { skip: !compiled },
  async () => {
    const { testsPlan, impactedChecks } = require("../../index.js");
    const root = join(repository, "test-cases/codebase-analysis/runtime-test-plan/fixture");
    const impact = await impactedChecks({ root, changedFiles: ["src/value.js"] });
    assert.deepEqual(
      impact.checks.map((check) => check.name),
      ["bun", "node"],
    );
    for (const [framework, files] of [
      ["bun", ["unit/second.spec.ts", "unit/value.test.ts"]],
      ["node", ["native/check.mjs"]],
    ]) {
      const report = await testsPlan({
        fullSuiteThreshold: "off",
        root,
        framework,
        changedFiles: ["src/value.js"],
      });
      assert.deepEqual(
        report.selectedTests.map((entry) => entry.testFile),
        files,
      );
      assert.equal(report.fallbackTriggered, false);
    }
  },
);

test("testsPlan traces scoped pytest fixtures", { skip: !compiled }, async () => {
  const { testsPlan } = require("../../index.js");
  const root = join(repository, "test-cases/language-parity/go-python");
  const selected = async (file) => {
    const plan = await testsPlan({
      fullSuiteThreshold: "off",
      root,
      framework: "python",
      changedFiles: [file],
    });
    assert.equal(plan.fallbackTriggered, false);
    return plan.selectedTests.map(({ testFile }) => testFile);
  };
  assert.deepEqual(await selected("studio/tones/palette.py"), [
    "studio/test_direct.py",
    "studio/test_fixture.py",
  ]);
  assert.deepEqual(await selected("studio/conftest.py"), ["studio/test_fixture.py"]);
});

const grebeRoot = join(repository, "test-cases/codebase-analysis/grebe-projects/fixture");
const seed = "start/seed.spec.ts";

for (const config of ["possible.yml", "unknown-name.yml", "consumer.yml"]) {
  test(`frameworkless Playwright setup consumers in ${config}`, { skip: !compiled }, async () => {
    const { testsPlan, testsImpact } = require("../../index.js");
    const options = { root: grebeRoot, config: join(grebeRoot, config) };
    const literal = config === "consumer.yml";
    const { camelizeValue } = require("../../planning-artifact-inputs");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    for (const [args, report] of [
      [["plan", "--changed-file"], await testsPlan({ ...options, changedFiles: [seed] })],
      [["impact"], await testsImpact({ ...options, entrypoints: [seed] })],
    ]) {
      const { stdout } = await execute(cli, [
        "tests",
        ...args,
        seed,
        "--root",
        grebeRoot,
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
  const { testsPlan } = require("../../index.js");
  const options = {
    fullSuiteThreshold: "off",
    root: grebeRoot,
    config: join(grebeRoot, "possible.yml"),
    changedFiles: [seed],
  };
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
