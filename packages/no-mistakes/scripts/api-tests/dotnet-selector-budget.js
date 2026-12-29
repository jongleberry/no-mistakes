const assert = require("node:assert/strict");
const { promisify } = require("node:util");
const { execFile } = require("node:child_process");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const repositoryRoot = join(__dirname, "../../../..");
const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiledAddonPath = addonPath && addonPath.endsWith(".node") ? addonPath : undefined;

const dotnetLinkedFiltersOverBudgetFixtureRoot = join(
  repositoryRoot,
  "fixtures",
  "test-plan",
  "dotnet-linked-filters-over-budget",
);
test(
  "compiled dotnet test plans explain over-budget target widening without widening linked targets",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const pathKey = Object.keys(process.env).find((key) => key.toLowerCase() === "path") || "PATH";
    const script = join(repositoryRoot, "fixtures", "napi", "dotnet-linked-filters.cjs");
    const { stdout } = await promisify(execFile)(
      process.execPath,
      [
        script,
        dotnetLinkedFiltersOverBudgetFixtureRoot,
        "managed/East.cs",
        "managed/West.cs",
        "managed/North.cs",
      ],
      {
        env: { ...process.env, [pathKey]: dotnetLinkedFiltersOverBudgetFixtureRoot },
        timeout: 15_000,
      },
    );
    const plan = JSON.parse(stdout);
    const eastClasses = Array.from(
      { length: 165 },
      (_, index) => `EastRegionalIntegrationScenario${index}`,
    ).sort();
    const eastFilter = eastClasses.map((name) => `FullyQualifiedName~${name}`).join("|");
    const linkedGroupFilter = [...eastClasses, "NorthRegionalIntegrationScenario"]
      .sort()
      .map((name) => `FullyQualifiedName~${name}`)
      .join("|");
    const overBudgetReason = "VSTest filter exceeds the command budget";

    assert.equal(plan.selectedTests.length, 3);

    const north = plan.selectedTests.find((entry) => entry.testFile === "managed/North.cs");
    assert.equal(north.fullSuite, false);
    assert.equal(north.fullSuiteReason, undefined);
    assert.equal(north.targets.length, 1);
    assert.equal(north.targets[0].config, "managed/LinkedChecks.csproj");
    assert.equal(north.targets[0].project, "LinkedChecks");
    assert.deepEqual(north.targets[0].runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      "FullyQualifiedName~NorthRegionalIntegrationScenario",
    ]);

    const east = plan.selectedTests.find((entry) => entry.testFile === "managed/East.cs");
    assert.equal(east.fullSuite, true);
    assert.equal(east.fullSuiteReason, overBudgetReason);
    assert.equal(east.targets.length, 2);
    const eastChecks = east.targets.find((target) => target.config === "managed/Checks.csproj");
    const eastLinked = east.targets.find(
      (target) => target.config === "managed/LinkedChecks.csproj",
    );
    assert.equal(eastChecks.project, "Checks");
    assert.deepEqual(eastChecks.runnerArgs, ["managed/Checks.csproj", "--no-restore"]);
    assert.equal(eastLinked.project, "LinkedChecks");
    assert.deepEqual(eastLinked.runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      eastFilter,
    ]);

    const west = plan.selectedTests.find((entry) => entry.testFile === "managed/West.cs");
    assert.equal(west.fullSuite, true);
    assert.equal(west.fullSuiteReason, overBudgetReason);
    assert.equal(west.targets.length, 1);
    assert.equal(west.targets[0].config, "managed/Checks.csproj");
    assert.equal(west.targets[0].project, "Checks");
    assert.deepEqual(west.targets[0].runnerArgs, ["managed/Checks.csproj", "--no-restore"]);

    assert.equal(plan.executionTargets.length, 2);
    const checksGroup = plan.executionTargets.find(
      (target) => target.config === "managed/Checks.csproj",
    );
    const linkedGroup = plan.executionTargets.find(
      (target) => target.config === "managed/LinkedChecks.csproj",
    );
    assert.equal(checksGroup.project, "Checks");
    assert.deepEqual(checksGroup.testFiles, ["managed/East.cs", "managed/West.cs"]);
    assert.deepEqual(checksGroup.runnerArgs, ["managed/Checks.csproj", "--no-restore"]);
    assert.equal(linkedGroup.project, "LinkedChecks");
    assert.deepEqual(linkedGroup.testFiles, ["managed/East.cs", "managed/North.cs"]);
    assert.deepEqual(linkedGroup.runnerArgs, [
      "managed/LinkedChecks.csproj",
      "--no-restore",
      "--filter",
      linkedGroupFilter,
    ]);
  },
);
