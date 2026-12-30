const assert = require("node:assert/strict");
const { fork, spawnSync } = require("node:child_process");
const { once } = require("node:events");
const { readFileSync } = require("node:fs");
const { copyFile, cp, mkdtemp, mkdir, rm, stat, utimes } = require("node:fs/promises");
const { tmpdir } = require("node:os");
const { join, resolve } = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const { Worker } = require("node:worker_threads");
const beforeAll = globalThis.beforeAll || require("node:test").before;
const test = globalThis.test || require("node:test").test;

require("./api-tests/deep-chain-stack-native");
require("./api-tests/json-created-native");

const repositoryRoot = join(__dirname, "..", "..", "..");
const fixtureRoot = join(repositoryRoot, "fixtures", "napi", "real-addon-dependencies");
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

for (const [flag, value, guidance] of [
  ["--lock-timeout", "1", /--lock-timeout.*--timeout/u],
  ["--invocation-timeout-ms", "100", /--invocation-timeout-ms/u],
]) {
  test(
    `planning-impact reports ${flag} in stderr and failure artifacts while waiting for the lock`,
    // Planning impact artifacts are unavailable on Windows (Node cannot verify private ACLs).
    { skip: process.platform === "win32" || !compiledAddonPath, timeout: 20_000 },
    async () => {
      const native = require(compiledAddonPath);
      const root = await mkdtemp(join(tmpdir(), "planning-impact-"));
      try {
        const output = join(root, "output");
        await mkdir(output, { mode: 0o700 });
        const manifest = join(output, "changed.txt");
        await copyFile(
          join(repositoryRoot, "fixtures/napi/planning-impact-artifacts/changed.txt"),
          manifest,
        );
        const token = await native.acquirePlanningArtifactLock(join(root, "invocation.lock"));
        try {
          const env = { ...process.env, NO_MISTAKES_LOCK_DIR: root };
          delete env["CARGO_BIN_EXE_no-mistakes"];
          const result = spawnSync(
            process.execPath,
            [
              join(__dirname, "../bin/no-mistakes.js"),
              "planning-impact",
              "--changed-files",
              manifest,
              "--output-dir",
              output,
              flag,
              value,
            ],
            {
              cwd: fixtureRoot,
              encoding: "utf8",
              timeout: 10_000,
              env,
            },
          );
          assert.ifError(result.error);
          assert.equal(result.status, 1, result.stderr);
          assert.match(result.stderr, guidance);
          assert.doesNotMatch(
            result.stderr,
            /lockTimeout|invocationTimeoutMs|\btimeout in seconds/u,
          );
          const diagnostic = result.stderr.slice(result.stderr.lastIndexOf("Error: "));
          for (const report of ["dependencies", "dependents", "symbols", "plan"]) {
            assert.equal(readFileSync(join(output, `${report}.stderr`), "utf8"), diagnostic);
          }
        } finally {
          await native.releasePlanningArtifactLock(token);
        }
      } finally {
        await rm(root, { recursive: true, force: true });
      }
    },
  );
}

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
require("./api-tests/component-imports-native");

require("./api-tests/native-plan-selectors");
