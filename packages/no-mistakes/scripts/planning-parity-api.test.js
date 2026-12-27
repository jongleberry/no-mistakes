const assert = require("node:assert/strict");
const { execFile, execFileSync } = require("node:child_process");
const { cp, mkdtemp, readFile, rm } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { dirname, join } = require("node:path");
const { promisify } = require("node:util");
const test = globalThis.test || require("node:test").test;

const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addonPath?.endsWith(".node");
const repository = join(__dirname, "../../..");
const root = join(repository, "test-cases/tests-plan-changes");
const fixture = join(repository, "fixtures/node-api/planning-parity");
const diffFile = join(root, "reports/planning.patch");
const execute = promisify(execFile);

test(
  "workspace subpaths survive exports edits and renames in both planners",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../index.js");
    const { camelizeValue } = require("../planning-artifact-inputs");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const root = await mkdtemp(join(tmpdir(), "lilac-quarry-"));
    try {
      await cp(join(repository, "fixtures/test-plan/quarry-resolution"), root, { recursive: true });
      const git = (...args) => execFileSync("git", ["-C", root, ...args]);
      git("init", "-q");
      git("add", ".");
      git(
        "-c",
        "user.name=Example",
        "-c",
        "user.email=example@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "quarry",
      );
      const manifest = "pods/fog/package.json";
      for (const edit of ["exports", "name"]) {
        await cp(join(root, "changes", edit + ".json"), join(root, manifest));
        for (const framework of [undefined, "vitest"]) {
          const plan = await testsPlan({
            root,
            framework,
            base: "HEAD",
            changedFiles: [manifest],
            globalConfigFallback: false,
          });
          const args = [
            "tests",
            "plan",
            ...(framework ? [framework] : []),
            "--root",
            root,
            "--base",
            "HEAD",
            "--changed-file",
            manifest,
            "--global-config-fallback",
            "false",
            "--format",
            "json",
          ];
          const { stdout } = await execute(cli, args);
          assert.deepEqual(plan, camelizeValue(JSON.parse(stdout)));
          assert.equal(plan.fallbackTriggered, false);
          assert.ok(
            plan.warnings.some(
              (warning) =>
                warning.type === "package-resolution-changed" && warning.file === manifest,
            ),
          );
          const expected = ["src/colors.test.ts", "src/hue.test.ts"];
          if (edit === "name") expected.push("src/petal.test.ts");
          assert.deepEqual(plan.selectedTests.map((test) => test.testFile).sort(), expected);
        }
      }
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  },
);

test(
  "impactedChecks accepts inline and file inputs from the same saved patch",
  { skip: !compiled },
  async () => {
    const { impactedChecks } = require("../index.js");
    const expected = JSON.parse(await readFile(join(fixture, "changed-files.snap"), "utf8"));
    const fromFile = await impactedChecks({ root, diffFile });
    const fromText = await impactedChecks({ root, diff: await readFile(diffFile, "utf8") });
    assert.deepEqual(fromFile.changed_files, expected);
    assert.deepEqual(fromFile, fromText);
  },
);

test(
  "Node planners reject head without base and accept an explicit revision pair",
  { skip: !compiled },
  async () => {
    const { impactedChecks, testsPlan } = require("../index.js");
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-planning-parity-"));
    try {
      await cp(root, directory, { recursive: true });
      const git = (...args) => execFileSync("git", ["-C", directory, ...args]);
      git("init", "-q");
      git("add", ".");
      git(
        "-c",
        "user.name=Example",
        "-c",
        "user.email=example@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "fixture",
      );
      const planning = { root: directory, framework: "vitest", head: "HEAD" };
      const impact = { root: directory, head: "HEAD" };
      await assert.rejects(testsPlan(planning), /head requires base/);
      await assert.rejects(impactedChecks(impact), /head requires base/);
      assert.deepEqual((await testsPlan({ ...planning, base: "HEAD" })).changedFiles, []);
      assert.deepEqual((await impactedChecks({ ...impact, base: "HEAD" })).changed_files, []);
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "impactedChecks rejects every conflicting patch source before I/O",
  { skip: !compiled },
  async () => {
    const { stdout } = await execute(
      process.execPath,
      [join(fixture, "conflicting-inputs.cjs"), root],
      { timeout: 5_000 },
    );
    assert.equal(stdout.trim(), "6 conflicts rejected");
  },
);

test(
  "Node planning reads a saved manifest and includes a comment only on request",
  { skip: !compiled },
  async () => {
    const { impactedChecks, testsPlan, testsComment } = require("../index.js");
    const changedFilesFile = join(root, "reports/changed-files.txt");
    const expected = JSON.parse(await readFile(join(fixture, "changed-files.snap"), "utf8"));
    const options = { root, changedFilesFile, framework: "vitest" };
    const plan = await testsPlan(options);
    const commented = await testsPlan({ ...options, includeComment: true });
    assert.deepEqual((await impactedChecks({ root, changedFilesFile })).changed_files, expected);
    assert.deepEqual(plan.changedFiles, expected);
    assert.deepEqual(
      plan.selectedTests.map(({ testFile }) => testFile),
      ["tests/example.test.ts"],
    );
    assert.equal(Object.hasOwn(plan, "comment"), false);
    assert.equal(commented.comment, await testsComment({ planJson: plan }));
    assert.match(commented.comment, /tests\/example\.test\.ts/);
  },
);

test(
  "Vitest plans trace pure barrel re-exports by imported name",
  { skip: !compiled },
  async () => {
    const { analyzeProject, testsPlan } = require("../index.js");
    const root = join(repository, "test-cases/codebase-analysis/vitest-barrel-by-export/fixture");
    const options = { framework: "vitest", environment: "pullRequest" };
    const unused = await testsPlan({ root, ...options, changedFiles: ["palette/unused.ts"] });
    assert.deepEqual(unused.selectedTests, []);
    assert.equal(unused.fallbackTriggered, false);

    const changedFiles = ["palette/cool.ts"];
    const direct = await testsPlan({ root, ...options, changedFiles });
    const batch = await analyzeProject({
      root,
      reports: [{ type: "testsPlan", ...options, changedFiles }],
    });
    assert.deepEqual(batch.reports[0].result, direct);
    assert.deepEqual(
      direct.selectedTests.map(({ testFile }) => testFile),
      ["tests/banner.test.ts"],
    );
    assert.deepEqual(direct.selectedTests[0].reasons[0].path, [
      "palette/cool.ts",
      "palette/index.ts#shade",
      "src/banner.ts",
      "tests/banner.test.ts",
    ]);
  },
);

test(
  "saved plan renderers retain parse context and accept camelCase",
  { skip: !compiled },
  async () => {
    const { testsComment, testsGraph, testsGraphMermaid } = require("../index.js");
    const plan = join(fixture, "fern.ts");
    const cause = "expected value at line 1 column 1";
    await assert.rejects(testsComment({ plan }), {
      message: `Failed to parse plan JSON. Make sure it is a valid output of \`tests plan\`.: ${cause}`,
    });
    for (const render of [testsGraph, testsGraphMermaid]) {
      await assert.rejects(render({ plan }), { message: `Failed to parse plan JSON.: ${cause}` });
    }
    for (const render of [testsComment, testsGraph, testsGraphMermaid]) {
      await assert.rejects(
        render({ plan: join(fixture, "empty-plan.json") }),
        /missing field `selected_tests` at line 1 column 2$/,
      );
      // CamelCase artifacts need key conversion before native validation.
      await assert.rejects(
        render({ plan: join(fixture, "../planning-temp-cleanup/plan.json") }),
        /Failed to parse plan JSON.*missing field/,
      );
      assert.deepEqual(
        await render({ plan: join(fixture, "camel-plan.json") }),
        await render({ plan: join(fixture, "legacy-plan.json") }),
      );
    }
  },
);

test(
  "legacy saved plans render and Node collects diagnostics around text outputs",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const plan = join(fixture, "legacy-plan.json");
    const graph = JSON.parse(await readFile(join(fixture, "legacy-graph.snap"), "utf8"));
    assert.deepEqual(await api.testsGraph({ plan }), graph);
    for (const operation of ["testsComment", "testsGraphMermaid"]) {
      const expected = await api[operation]({ plan });
      const observed = await api.collectDiagnostics(operation, { plan });
      assert.equal(typeof expected, "string");
      assert.equal(observed.result, expected);
      assert.ok(observed.diagnostics.timings.some(({ label }) => label === "invocation.dispatch"));
    }
  },
);

test(
  "Node text renderers preserve the machine-readable invocation lock error",
  { skip: !compiled },
  async () => {
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-planning-lock-"));
    const env = { ...process.env, NO_MISTAKES_LOCK_DIR: directory };
    delete env["CARGO_BIN_EXE_no-mistakes"];
    try {
      const { stdout } = await execute(
        process.execPath,
        [join(fixture, "text-lock.cjs"), join(fixture, "legacy-plan.json")],
        { env, timeout: 5_000 },
      );
      assert.equal(stdout.trim(), "2 structured lock errors");
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "Swift extension helpers keep their selection paths and target",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../index.js");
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
  const { testsPlan } = require("../index.js");
  const changedFiles = [
    "App/Tests/AppTests/Inherited.swift",
    "App/Tests/AppTests/Qualified.swift",
    "Plain/Tests/PlainTests/Ordinary.swift",
  ];
  const plan = await testsPlan({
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
    const { testsPlan, impactedChecks } = require("../index.js");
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
      const report = await testsPlan({ root, framework, changedFiles: ["src/value.js"] });
      assert.deepEqual(
        report.selectedTests.map((entry) => entry.testFile),
        files,
      );
      assert.equal(report.fallbackTriggered, false);
    }
  },
);

test("testsPlan traces scoped pytest fixtures", { skip: !compiled }, async () => {
  const { testsPlan } = require("../index.js");
  const root = join(repository, "test-cases/language-parity/go-python");
  const selected = async (file) => {
    const plan = await testsPlan({ root, framework: "python", changedFiles: [file] });
    assert.equal(plan.fallbackTriggered, false);
    return plan.selectedTests.map(({ testFile }) => testFile);
  };
  assert.deepEqual(await selected("studio/tones/palette.py"), [
    "studio/test_direct.py",
    "studio/test_fixture.py",
  ]);
  assert.deepEqual(await selected("studio/conftest.py"), ["studio/test_fixture.py"]);
});

test(
  "Node testsPlan matches the Cargo CLI on saved uncertain reads",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../index.js");
    const { camelizeValue } = require("../planning-artifact-inputs");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const workspace = join(repository, "test-cases/test-plan/cargo-workspace-plan/shared-helper");
    const changedFile = "data/values.txt";
    const report = await testsPlan({
      root: workspace,
      framework: "cargo",
      changedFiles: [changedFile],
    });
    const args = ["tests", "plan", "cargo", "--root", workspace, "--changed-file", changedFile];
    const { stdout } = await execute(cli, [...args, "--format", "json"]);
    assert.deepEqual(report, camelizeValue(JSON.parse(stdout)));
    assert.equal(report.fallbackTriggered, true);
  },
);

test(
  "Node testsPlan warns on deleted tsconfig and matches environment warning rules",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const deleted = await cjs.testsPlan({
      root: join(repository, "fixtures/test-plan/lilac-tsconfig-deleted"),
      framework: "vitest",
      changedFiles: ["tsconfig.json"],
    });
    assert.deepEqual(
      await esm.testsPlan({
        root: join(repository, "fixtures/test-plan/lilac-tsconfig-deleted"),
        framework: "vitest",
        changedFiles: ["tsconfig.json"],
      }),
      deleted,
    );
    assert.ok(
      deleted.warnings.some(
        (warning) =>
          warning.type === "typescript-config-unaccounted" && warning.file === "tsconfig.json",
      ),
    );
    const deletedClean = await cjs.testsPlan({
      root: join(repository, "fixtures/test-plan/lilac-tsconfig-deleted-clean"),
      framework: "vitest",
      changedFiles: ["data.json"],
    });
    assert.ok(
      deletedClean.warnings.every((warning) => warning.type !== "typescript-config-unaccounted"),
    );

    const envPlan = await cjs.testsPlan({
      root: join(repository, "fixtures/test-plan/lilac-runtime"),
      framework: "vitest",
      changedFiles: [".env"],
    });
    assert.ok(
      envPlan.warnings.some(
        (warning) => warning.type === "runner-environment-unaccounted" && warning.file === ".env",
      ),
    );
    const envClean = await cjs.testsPlan({
      root: join(repository, "fixtures/test-plan/lilac-runtime-clean"),
      framework: "vitest",
      changedFiles: [".env.example"],
    });
    assert.deepEqual(envClean.unaccountedChangedFiles, [".env.example"]);
    assert.ok(
      envClean.warnings.every((warning) => warning.type !== "runner-environment-unaccounted"),
    );
  },
);

test("only impact honors a suite-excluded snapshot override", { skip: !compiled }, async () => {
  const { testsImpact, testsPlan } = require("../index.js");
  const { camelizeValue } = require("../planning-artifact-inputs");
  const cli =
    process.env.NO_MISTAKES_TEST_CLI_PATH ||
    join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
  const root = join(repository, "fixtures/test-plan/external-snapshot-owner");
  const snapshot = "__snapshots__/excluded.test.ts.snap";
  for (const file of [".no-mistakes.yml", "override.yml"]) {
    const config = join(root, file);
    const common = ["--root", root, "--config", config, "--format", "json"];
    const plan = await testsPlan({ root, config, framework: "vitest", changedFiles: [snapshot] });
    const planned = await execute(cli, [
      "tests",
      "plan",
      "vitest",
      "--changed-file",
      snapshot,
      ...common,
    ]);
    assert.deepEqual(plan, camelizeValue(JSON.parse(planned.stdout)));
    assert.deepEqual(plan.selectedTests, []);
    const impact = await testsImpact({ root, config, entrypoints: [snapshot] });
    const impacted = await execute(cli, ["tests", "impact", snapshot, ...common]);
    assert.deepEqual(impact, camelizeValue(JSON.parse(impacted.stdout)));
    assert.deepEqual(
      impact.selectedTests.map((test) => test.testFile),
      file === "override.yml" ? ["excluded.test.ts"] : [],
    );
  }
});

test(
  "testsPlan forwards diffStdin and diffCommand with CLI parity",
  { skip: !compiled },
  async () => {
    const { testsPlan } = require("../index.js");
    const { camelizeValue } = require("../planning-artifact-inputs");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addonPath), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const diffCommand =
      "node ../../fixtures/node-api/planning-parity/print-diff.cjs reports/planning.patch";

    const fromFile = await testsPlan({ root, framework: "vitest", diffFile });
    const fromCommand = await testsPlan({ root, framework: "vitest", diffCommand });
    assert.deepEqual(fromCommand, fromFile);

    const { stdout: cliCommandOut } = await execute(cli, [
      "tests",
      "plan",
      "vitest",
      "--root",
      root,
      "--diff-command",
      diffCommand,
      "--format",
      "json",
    ]);
    assert.deepEqual(fromCommand, camelizeValue(JSON.parse(cliCommandOut)));

    const patch = await readFile(diffFile);
    const stdinNodeOut = execFileSync(
      process.execPath,
      [join(fixture, "plan-diff-stdin.cjs"), root],
      { input: patch, encoding: "utf8", timeout: 15_000 },
    );
    const fromStdin = JSON.parse(stdinNodeOut);
    assert.deepEqual(fromStdin, fromFile);

    const cliStdinOut = execFileSync(
      cli,
      ["tests", "plan", "vitest", "--root", root, "--diff-stdin", "--format", "json"],
      { input: patch, encoding: "utf8", timeout: 15_000 },
    );
    assert.deepEqual(fromStdin, camelizeValue(JSON.parse(cliStdinOut)));

    await assert.rejects(
      testsPlan({ root, framework: "vitest", diffStdin: true, diffCommand }),
      /mutually exclusive/,
    );
  },
);

const grebeRoot = join(repository, "test-cases/codebase-analysis/grebe-projects/fixture");
const seed = "start/seed.spec.ts";

for (const config of ["possible.yml", "unknown-name.yml", "consumer.yml"]) {
  test(`frameworkless Playwright setup consumers in ${config}`, { skip: !compiled }, async () => {
    const { testsPlan, testsImpact } = require("../index.js");
    const options = { root: grebeRoot, config: join(grebeRoot, config) };
    const literal = config === "consumer.yml";
    const { camelizeValue } = require("../planning-artifact-inputs");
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
  const { testsPlan } = require("../index.js");
  const options = {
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
