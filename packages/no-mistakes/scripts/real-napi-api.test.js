const assert = require("node:assert/strict");
const { promisify } = require("node:util");
const { execFile, fork } = require("node:child_process");
const { once } = require("node:events");
const { readFileSync } = require("node:fs");
const { copyFile, cp, mkdtemp, mkdir, rm, stat, utimes } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const { Worker } = require("node:worker_threads");
const beforeAll = globalThis.beforeAll || require("node:test").before;
const test = globalThis.test || require("node:test").test;

require("./api-tests/json-created-native");

const repositoryRoot = join(__dirname, "..", "..", "..");
const fixtureRoot = join(repositoryRoot, "fixtures", "napi", "real-addon-dependencies");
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
const dotnetLinkedFiltersOverBudgetFixtureRoot = join(
  repositoryRoot,
  "fixtures",
  "test-plan",
  "dotnet-linked-filters-over-budget",
);
const pathsPrecedenceFixtureRoot = join(repositoryRoot, "fixtures", "tsconfig", "paths-precedence");
const boundedImportClosureFixtureRoot = join(
  repositoryRoot,
  "fixtures",
  "codebase",
  "dependencies",
  "bounded-import-closure",
);
const lockHolderFixture = join(
  repositoryRoot,
  "fixtures",
  "napi",
  "planning-artifact-lock",
  "hold.js",
);
const workerLockHolderFixture = join(
  repositoryRoot,
  "fixtures",
  "napi",
  "planning-artifact-lock",
  "worker.js",
);
const expectedReport = JSON.parse(readFileSync(join(fixtureRoot, "expected.json"), "utf8"));
const freshTopologyFixture = join(repositoryRoot, "fixtures", "napi", "fresh-topology");
const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiledAddonPath = addonPath && addonPath.endsWith(".node") ? addonPath : undefined;

beforeAll(async () => {
  if (compiledAddonPath) {
    require("../index.js");
    await import("../index.mjs");
  }
});

test(
  "compiled async N-API dependencies API matches the CLI fixture contract",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    assert.equal(resolve(addonPath), addonPath);
    assert.match(addonPath, /\.node$/);

    const api = require("../index.js");
    const pendingReport = api.dependencies({
      root: fixtureRoot,
      files: ["entry.ts"],
      relationships: ["import"],
    });

    assert.equal(typeof pendingReport.then, "function");
    assert.deepEqual(await pendingReport, expectedReport);
  },
);

test(
  "compiled async N-API lists and reads the bundled agent skills",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const pendingList = api.listSkills();
    assert.equal(typeof pendingList.then, "function");
    const { skills } = await pendingList;
    const names = skills.map((skill) => skill.name);
    assert.ok(names.includes("no-mistakes") && names.includes("postgresql-rules"), `${names}`);
    assert.deepEqual(names, [...names].sort());
    assert.ok(skills.every((skill) => skill.description.length > 0 && !("text" in skill)));

    const document = await api.getSkill({ name: "postgresql-rules" });
    assert.equal(document.name, "postgresql-rules");
    assert.ok(document.text.startsWith("---\nname: postgresql-rules\n"));
    assert.equal(
      document.description,
      skills.find((skill) => skill.name === "postgresql-rules").description,
    );

    await assert.rejects(api.getSkill({ name: "postgres-no-offset" }), (error) => {
      assert.match(error.message, /unknown skill `postgres-no-offset`/);
      assert.match(error.message, /Valid skills: .*queue-rules/);
      return true;
    });
  },
);

function workflowPaths(topology) {
  return topology.workflows.map((workflow) => workflow.path).sort();
}

function jobIds(topology) {
  return topology.jobs.map((job) => job.id).sort();
}

async function batchedTopology(api, options) {
  const result = await api.analyzeProject({
    ...options,
    reports: [{ type: "ciTopology" }],
  });
  return result.reports[0].result;
}

test(
  "compiled topology calls read workflow and inherited config changes from the current filesystem",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-fresh-topology-"));
    const root = join(directory, "project");
    const workflows = join(root, ".github", "workflows");
    const inheritedConfig = join(root, "configs", "inherited.yml");
    try {
      await cp(join(freshTopologyFixture, "project"), root, { recursive: true });
      const api = require("../index.js");

      assert.deepEqual(workflowPaths(await api.ciTopology({ root })), [
        ".github/workflows/initial.yml",
      ]);

      await copyFile(
        join(freshTopologyFixture, "changes", "workflow-edited.yml"),
        join(workflows, "initial.yml"),
      );
      assert.deepEqual(jobIds(await api.ciTopology({ root })), [
        ".github/workflows/initial.yml#edited",
      ]);

      await copyFile(
        join(freshTopologyFixture, "changes", "workflow-added.yml"),
        join(workflows, "added.yml"),
      );
      assert.deepEqual(workflowPaths(await api.ciTopology({ root })), [
        ".github/workflows/added.yml",
        ".github/workflows/initial.yml",
      ]);

      await rm(join(workflows, "initial.yml"));
      assert.deepEqual(workflowPaths(await api.ciTopology({ root })), [
        ".github/workflows/added.yml",
      ]);

      const originalConfigStat = await stat(inheritedConfig);
      const inheritedOptions = { root, config: "configs/inherited.yml" };
      const firstInherited = await api.ciTopology(inheritedOptions);
      assert.deepEqual(workflowPaths(firstInherited), ["inherited/first/first.yml"]);
      assert.deepEqual(await batchedTopology(api, inheritedOptions), firstInherited);

      // Keep the timestamp stable: freshness must not depend on config metadata.
      await copyFile(
        join(freshTopologyFixture, "changes", "inherited-config-updated.yml"),
        inheritedConfig,
      );
      await utimes(inheritedConfig, originalConfigStat.atime, originalConfigStat.mtime);
      const updatedInherited = await api.ciTopology(inheritedOptions);
      assert.deepEqual(workflowPaths(updatedInherited), ["inherited/second/second.yml"]);
      assert.deepEqual(await batchedTopology(api, inheritedOptions), updatedInherited);
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "compiled async N-API test plans preserve runner selectors and match analyzeProject",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const root = join(selectorGroupingFixtureRoot, "cargo");
    const options = {
      root,
      framework: "cargo",
      environment: "all",
      changedFiles: ["app/src/lib.rs"],
    };
    const direct = await require("../index.js").testsPlan(options);
    const batched = await require("../index.js").analyzeProject({
      root,
      reports: [
        {
          type: "testsPlan",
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
      root: selectorGroupingFixtureRoot,
      config: join(selectorGroupingFixtureRoot, "swift", ".no-mistakes.yml"),
      framework: "swift",
      environment: "all",
      changedFiles: ["swift/Sources/App/Value.swift"],
    };
    const swiftDirect = await require("../index.js").testsPlan(swiftOptions);
    const swiftBatched = await require("../index.js").analyzeProject({
      root: swiftOptions.root,
      config: swiftOptions.config,
      reports: [
        {
          type: "testsPlan",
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

test(
  "compiled dependencies APIs match TypeScript paths precedence",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const options = {
      root: pathsPrecedenceFixtureRoot,
      files: ["src/entry.ts"],
      relationships: ["import"],
    };
    const direct = await api.dependencies(options);
    const aggregate = await api.analyzeProject({
      root: pathsPrecedenceFixtureRoot,
      reports: [
        { type: "dependencies", files: options.files, relationships: options.relationships },
      ],
    });

    assert.deepEqual(aggregate.reports[0].result, direct);
    assert.deepEqual(
      direct.files.map((file) => (file.path || file.module).replaceAll("\\", "/")),
      [
        "src/exact.ts",
        "src/first-tie/value/detail.ts",
        "src/longest-prefix/pecific/detail.ts",
        "src/replacement/value.ts",
        "shadowed/value",
      ],
    );
  },
);

test(
  "compiled dependencies compact projection matches standalone and batched analyzeProject",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const options = {
      root: boundedImportClosureFixtureRoot,
      files: ["web/app/page.tsx"],
      relationships: ["import-static", "import-dynamic", "import-type"],
      candidateInclude: ["web/**"],
      candidateExclude: ["**/*.test.*"],
      projection: "paths",
    };
    const direct = await api.dependencies(options);
    const aggregate = await api.analyzeProject({
      root: boundedImportClosureFixtureRoot,
      reports: [{ type: "dependencies", ...options }],
    });

    assert.deepEqual(aggregate.reports[0].result, direct);
    assert.deepEqual(Object.keys(direct).sort(), ["diagnostics", "files"]);
    assert.ok(Array.isArray(direct.files));
    assert.ok(
      direct.files.some((path) => path.replaceAll("\\", "/").endsWith("packages/ui/src/button.ts")),
    );
    assert.ok(
      direct.files.some((path) =>
        path.replaceAll("\\", "/").endsWith("packages/data/src/registry.ts"),
      ),
    );
    assert.equal(
      direct.files.some((path) => path.includes("page.test") || path.includes("unrelated.test")),
      false,
    );
  },
);

test(
  "compiled internal N-API lock serializes separate Node processes",
  { skip: !compiledAddonPath },
  async () => {
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-napi-lock-"));
    const lockPath = join(directory, "artifact.lock");
    const native = require(addonPath);
    const child = fork(lockHolderFixture, [lockPath], {
      env: { ...process.env, NO_MISTAKES_TEST_NAPI_ADDON_PATH: addonPath },
      stdio: ["ignore", "ignore", "inherit", "ipc"],
    });
    let parentToken;
    try {
      const [message] = await once(child, "message");
      assert.equal(message, "locked");
      await assert.rejects(
        native.acquirePlanningArtifactLock(lockPath),
        /planning artifact lock is busy/,
      );

      const exited = once(child, "exit");
      child.send("release");
      assert.deepEqual(await exited, [0, null]);
      parentToken = await native.acquirePlanningArtifactLock(lockPath);
      await native.releasePlanningArtifactLock(parentToken);
      parentToken = undefined;
    } finally {
      if (parentToken !== undefined) await native.releasePlanningArtifactLock(parentToken);
      child.kill();
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "compiled internal N-API lock is released when a worker terminates",
  { skip: !compiledAddonPath },
  async () => {
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-napi-worker-lock-"));
    const lockPath = join(directory, "artifact.lock");
    const worker = new Worker(workerLockHolderFixture, {
      workerData: { addonPath, lockPath },
    });
    let child;
    try {
      const [message] = await once(worker, "message");
      assert.equal(message, "locked");
      assert.equal(await worker.terminate(), 1);

      child = fork(lockHolderFixture, [lockPath], {
        env: { ...process.env, NO_MISTAKES_TEST_NAPI_ADDON_PATH: addonPath },
        stdio: ["ignore", "ignore", "inherit", "ipc"],
      });
      const [childMessage] = await Promise.race([
        once(child, "message"),
        delay(2_000, undefined, { ref: false }).then(() => {
          throw new Error("terminated worker retained its planning artifact lock");
        }),
      ]);
      assert.equal(childMessage, "locked");
      const exited = once(child, "exit");
      child.send("release");
      assert.deepEqual(await exited, [0, null]);
      child = undefined;
    } finally {
      await worker.terminate();
      child?.kill();
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "compiled internal N-API rename preserves an existing destination and claims a vacant one",
  { skip: !compiledAddonPath },
  async () => {
    const directory = await mkdtemp(join(tmpdir(), "no-mistakes-napi-rename-"));
    const source = join(directory, "source");
    const destination = join(directory, "destination");
    try {
      await mkdir(source);
      await mkdir(destination);
      const native = require(addonPath);
      assert.equal(await native.renameNoReplace(source, destination), false);
      assert.equal((await stat(source)).isDirectory(), true);
      assert.equal((await stat(destination)).isDirectory(), true);
      await rm(destination, { recursive: true });
      assert.equal(await native.renameNoReplace(source, destination), true);
      await assert.rejects(stat(source), { code: "ENOENT" });
      assert.equal((await stat(destination)).isDirectory(), true);
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  },
);

test(
  "compiled deadline evidence retains opaque roots and alias uncertainty without ordinary changes",
  { skip: !compiledAddonPath, timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(
      repositoryRoot,
      "test-cases",
      "integration-tests",
      "declared-deadlines",
      "fixture",
    );
    const options = { root, config: "review.yml" };
    const baseline = await api.check(options);
    const evidence = await api.check({ ...options, includeRunnerConfigDeadlines: true });
    const { runnerConfigDeadlines, ...ordinary } = evidence;
    assert.deepEqual(ordinary, baseline);
    assert.deepEqual(await esm.check({ ...options, includeRunnerConfigDeadlines: true }), evidence);
    const vitest = runnerConfigDeadlines.find((runner) => runner.framework === "vitest");
    assert.equal(vitest.configs.length, 4);
    assert.ok(
      vitest.configs.some(
        (config) => config.status === "failed" && config.error.includes("unsupported opaque"),
      ),
    );
    const projects = runnerConfigDeadlines
      .find((runner) => runner.framework === "playwright")
      .configs.flatMap((config) => config.projects);
    assert.ok(projects.some((project) => project.case.reason === "unprovedBinding"));
    assert.ok(
      projects.some(
        (project) => project.policyName === "direct" && project.case.milliseconds === 1,
      ),
    );
    const batched = await api.analyzeProject({
      ...options,
      reports: [{ type: "check", includeRunnerConfigDeadlines: true }, { type: "check" }],
    });
    assert.deepEqual(batched.reports[0].result, evidence);
    assert.deepEqual(batched.reports[1].result, baseline);
  },
);

require("./github-actions-download-integrity-api.test.js");
require("./github-actions-opt-in-policies-api.test.js");
require("./invocation-diagnostics-api.test.js");
require("./real-napi-progress.test.js");
require("./api-tests/kotlin-jvm-native");
require("./api-tests/resource-paths-native");
require("./api-tests/json-types-native");
require("./api-tests/vitest-directory-native");
