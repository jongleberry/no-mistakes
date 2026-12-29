const assert = require("node:assert/strict");
const { promisify } = require("node:util");
const { execFile } = require("node:child_process");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const repositoryRoot = join(__dirname, "../../../..");
const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiledAddonPath = addonPath && addonPath.endsWith(".node") ? addonPath : undefined;

const selectorGroupingFixtureRoot = join(
  repositoryRoot,
  "fixtures",
  "test-plan",
  "test-runner-selector-grouping",
);
const dotnetLinkedFiltersFixtureRoot = join(
  repositoryRoot,
  "fixtures",
  "test-plan",
  "dotnet-linked-filters",
);
test(
  "compiled async N-API test plans preserve runner selectors and match analyzeProject",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const root = join(selectorGroupingFixtureRoot, "cargo");
    const options = {
      fullSuiteThreshold: "off",
      root,
      framework: "cargo",
      environment: "all",
      changedFiles: ["app/src/lib.rs"],
    };
    const direct = await require("../../index.js").testsPlan(options);
    const batched = await require("../../index.js").analyzeProject({
      root,
      reports: [
        {
          type: "testsPlan",
          fullSuiteThreshold: "off",
          framework: options.framework,
          environment: options.environment,
          changedFiles: options.changedFiles,
        },
      ],
    });

    assert.deepEqual(batched.reports[0].result, direct);
    assert.deepEqual(
      direct.executionTargets.map(({ runnerArgs, testFiles }) => ({ runnerArgs, testFiles })),
      [
        {
          runnerArgs: ["--manifest-path", "app/Cargo.toml", "-p", "app", "--test", "a"],
          testFiles: ["app/tests/a.rs"],
        },
        {
          runnerArgs: ["--manifest-path", "app/Cargo.toml", "-p", "app", "--test", "b"],
          testFiles: ["app/tests/b.rs"],
        },
      ],
    );

    const swiftOptions = {
      fullSuiteThreshold: "off",
      root: selectorGroupingFixtureRoot,
      config: join(selectorGroupingFixtureRoot, "swift", ".no-mistakes.yml"),
      framework: "swift",
      environment: "all",
      changedFiles: ["swift/Sources/App/Value.swift"],
    };
    const swiftDirect = await require("../../index.js").testsPlan(swiftOptions);
    const swiftBatched = await require("../../index.js").analyzeProject({
      root: swiftOptions.root,
      config: swiftOptions.config,
      reports: [
        {
          type: "testsPlan",
          fullSuiteThreshold: "off",
          framework: swiftOptions.framework,
          environment: swiftOptions.environment,
          changedFiles: swiftOptions.changedFiles,
        },
      ],
    });
    assert.deepEqual(swiftBatched.reports[0].result, swiftDirect);
    assert.deepEqual(
      swiftDirect.executionTargets.map(({ runnerArgs, testFiles }) => ({ runnerArgs, testFiles })),
      [
        {
          runnerArgs: ["--package-path", "swift", "--filter", "^AlphaTests\\.(Alpha)/"],
          testFiles: ["swift/Tests/AlphaTests/Alpha.swift"],
        },
        {
          runnerArgs: ["--package-path", "swift", "--filter", "^BetaTests\\.(Beta)/"],
          testFiles: ["swift/Tests/BetaTests/Beta.swift"],
        },
      ],
    );
  },
);

test(
  "compiled dotnet test plans narrow linked target filters independently",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    // Start with the fixture PATH so native MSBuild lookup cannot inherit the runner SDK.
    const pathKey = Object.keys(process.env).find((key) => key.toLowerCase() === "path") || "PATH";
    const script = join(repositoryRoot, "fixtures", "napi", "dotnet-linked-filters.cjs");
    const { stdout } = await promisify(execFile)(
      process.execPath,
      [script, dotnetLinkedFiltersFixtureRoot],
      {
        env: { ...process.env, [pathKey]: dotnetLinkedFiltersFixtureRoot },
        timeout: 15_000,
      },
    );
    const plan = JSON.parse(stdout);
    const eastFilter =
      "FullyQualifiedName~EastRegionalAlphaScenario|FullyQualifiedName~EastRegionalBetaScenario";
    const northFilter = "FullyQualifiedName~NorthRegionalIntegrationScenario";
    const linkedGroupFilter = `${eastFilter}|${northFilter}`;

    assert.equal(plan.selectedTests.length, 2);
    const east = plan.selectedTests.find((test) => test.testFile === "managed/East.cs");
    assert.equal(east.fullSuite, false);
    assert.equal(east.fullSuiteReason, undefined);
    assert.equal(east.targets.length, 2);
    const checks = east.targets.find((target) => target.config === "managed/Checks.csproj");
    const linked = east.targets.find((target) => target.config === "managed/LinkedChecks.csproj");
    assert.equal(checks.project, "Checks");
    assert.deepEqual(checks.runnerArgs, [
      "managed/Checks.csproj",
      "--no-restore",
      "--filter",
      eastFilter,
    ]);
    assert.equal(linked.project, "LinkedChecks");
    assert.deepEqual(linked.runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      eastFilter,
    ]);

    const north = plan.selectedTests.find((test) => test.testFile === "managed/North.cs");
    assert.equal(north.fullSuite, false);
    assert.equal(north.fullSuiteReason, undefined);
    assert.equal(north.targets.length, 1);
    const northTarget = north.targets[0];
    assert.equal(northTarget.config, "managed/LinkedChecks.csproj");
    assert.equal(northTarget.project, "LinkedChecks");
    assert.deepEqual(northTarget.runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      northFilter,
    ]);

    assert.equal(plan.executionTargets.length, 2);
    const checksGroup = plan.executionTargets.find(
      (target) => target.config === "managed/Checks.csproj",
    );
    const linkedGroup = plan.executionTargets.find(
      (target) => target.config === "managed/LinkedChecks.csproj",
    );
    assert.equal(checksGroup.project, "Checks");
    assert.deepEqual(checksGroup.testFiles, ["managed/East.cs"]);
    assert.deepEqual(checksGroup.runnerArgs, [
      "managed/Checks.csproj",
      "--no-restore",
      "--filter",
      eastFilter,
    ]);
    assert.equal(linkedGroup.project, "LinkedChecks");
    assert.deepEqual(linkedGroup.testFiles, ["managed/East.cs", "managed/North.cs"]);
    assert.deepEqual(linkedGroup.runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      linkedGroupFilter,
    ]);
    assert.notEqual(checksGroup.runnerArgs[3], linkedGroup.runnerArgs[3]);
  },
);

require("./dotnet-selector-budget");
