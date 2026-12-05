const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const { cpSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const path = require("node:path");
const { test } = require("node:test");
const YAML = require("yaml");
const {
  CRATE_JOBS,
  buildGraph,
  expandReverseDeps,
  loadWorkspaceGraph,
  selectRustCrates,
} = require("./rust-crate-scope.cjs");
const { triggersRust } = require("./rust-pr-scope.cjs");
const { clippyArgs } = require("./rust-clippy-scope.cjs");
const artifactFixture = require("../../test-cases/build-artifact-source/scenarios.json");

const REPO_ROOT = path.resolve(__dirname, "../..");
const graph = loadWorkspaceGraph(REPO_ROOT);
const workflow = YAML.parse(readFileSync(path.join(__dirname, "../workflows/ci.yml"), "utf8"));

const jobs = (...on) =>
  Object.fromEntries(CRATE_JOBS.map(({ output }) => [output, on.includes(output)]));
const withNapi = (...selected) => jobs("rust-napi", ...selected);
const ALL = jobs(...CRATE_JOBS.map(({ output }) => output));
const NONE = jobs();
const select = (paths) =>
  selectRustCrates(
    paths.map((filePath) => ({ status: "M", path: filePath })),
    { triggersRust, graph },
  );
const check = (filePath, expected, all = false) => {
  const { rust, all: actualAll, jobs: actualJobs } = select([filePath]);
  assert.deepEqual(
    { rust, all: actualAll, jobs: actualJobs },
    { rust: true, all, jobs: expected },
    filePath,
  );
};
const runScopeCli = (args = [], input = "") =>
  spawnSync(process.execPath, [path.join(__dirname, "rust-pr-scope.cjs"), ...args], {
    input,
    encoding: "utf8",
  });
const gateBaseEnv = {
  ...process.env,
  PATCH_REQUIRED: "true",
  RUST_REQUIRED: "true",
  MACOS_REQUIRED: "true",
  WINDOWS_REQUIRED: "true",
  MACOS_EVENT: "pull_request",
};
const runTestsGate = (results, extraEnv = {}) =>
  spawnSync(process.execPath, [path.join(__dirname, "tests-gate.cjs")], {
    encoding: "utf8",
    env: { ...gateBaseEnv, RESULTS: JSON.stringify(results), ...extraEnv },
  });

test("workspace graph loads Cargo manifests and transitive reverse dependencies", () => {
  const expectedMembers =
    "no-mistakes no-mistakes-napi no-mistakes-lockfile no-mistakes-invocation no-mistakes-metrics no-mistakes-rules-quality no-mistakes-coverage no-mistakes-rule-kernel no-mistakes-ts-facts";
  for (const m of expectedMembers.split(" ")) assert.ok(graph.names.has(m), m);
  for (const { dir } of graph.members) assert.match(dir, /^crates\//);
  const fromCoverage = expandReverseDeps(["no-mistakes-coverage"], graph);
  assert.ok(fromCoverage.has("no-mistakes-rules-quality") && fromCoverage.has("no-mistakes"));
  assert.ok(!fromCoverage.has("no-mistakes-lockfile"));
  const fromInvocation = expandReverseDeps(["no-mistakes-invocation"], graph);
  assert.ok(fromInvocation.has("no-mistakes-lockfile") && fromInvocation.has("no-mistakes"));
  assert.ok(!fromInvocation.has("no-mistakes-coverage"));
});

test("leaf crate and no-mistakes changes select crates plus transitive reverse dependencies", () => {
  for (const [filePath, expected] of [
    ["crates/no-mistakes-lockfile/src/lib.rs", withNapi("rust-lockfile")],
    ["crates/no-mistakes-rules-actions/src/download_integrity.rs", withNapi("rust-actions-rules")],
    [
      "crates/no-mistakes-invocation/src/invocation.rs",
      withNapi("rust-lockfile", "rust-invocation"),
    ],
    ["crates/no-mistakes-coverage/src/lib.rs", withNapi("rust-complexity", "rust-coverage")],
    ["crates/no-mistakes-metrics/src/lib.rs", withNapi("rust-complexity")],
    [
      "crates/no-mistakes-ts-facts/src/ast.rs",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-postgres",
        "rust-rule-kernel",
        "rust-ts-facts",
      ),
    ],
    [
      "crates/no-mistakes-rule-kernel/src/lib.rs",
      withNapi("rust-actions-rules", "rust-complexity", "rust-postgres", "rust-rule-kernel"),
    ],
    ["crates/no-mistakes-napi/src/lib.rs", withNapi()],
    ["crates/no-mistakes-postgres-sql/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes-postgres-engine/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes-postgres-rules/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes-ts-analysis/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes/src/lib.rs", withNapi()],
    [
      "crates/no-mistakes/tests/common/saved_fixture.rs",
      withNapi("rust-lockfile", "rust-invocation"),
    ],
  ]) {
    check(filePath, expected);
  }
  assert.deepEqual([...select(["crates/no-mistakes/src/lib.rs"]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
  ]);
});

test("workspace inputs, shared fixtures, and unknown paths fail open to every crate", () => {
  const failOpenPaths =
    "Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml .github/workflows/ci.yml .github/scripts/rust-crate-scope.cjs packages/no-mistakes/index.js docs/rules/example.md crates/AGENTS.md crates/no-mistakes/fixtures/ts-resolver/case/index.ts fixtures/check-runner/empty/file.ts test-cases/shared-unmapped/fixture.ts unknown/input.js";
  for (const filePath of failOpenPaths.split(" ")) check(filePath, ALL, true);
});

test("a saved SQL fixture selects N-API without selecting upstream TypeScript suites", () => {
  const { jobs } = select(["fixtures/postgres/erased-visit/walk.sql"]);
  assert.equal(jobs["rust-napi"], true);
  assert.equal(jobs["rust-rule-kernel"], false);
  assert.equal(jobs["rust-ts-facts"], false);
});

test("fixture-backed tests select crates whose tests load each fixture tree", () => {
  const sqlFixture = "fixtures/postgres/erased-visit/walk.sql";
  assert.equal(select([sqlFixture]).jobs["rust-postgres"], true);
  for (const kind of ["direct", "parameterized"]) {
    const snapshot = `crates/no-mistakes/tests/common/snapshots/postgres_positional_suffixes_${kind}.snap`;
    check(snapshot, withNapi("rust-postgres"));
  }
  check("fixtures/coverage/standard_records.lcov", withNapi("rust-complexity", "rust-coverage"));
  check(
    "fixtures/invocation/deadline-json/unicode.json",
    withNapi("rust-lockfile", "rust-invocation"),
  );
  check(
    "test-cases/rules/github-actions-download-integrity/fixture/helpers/.no-mistakes.yml",
    withNapi("rust-actions-rules"),
  );
  check(
    "test-cases/rules/github-actions-script-expressions/fixture/pass/.no-mistakes.yml",
    withNapi("rust-actions-rules"),
  );
  for (const filePath of [
    "fixtures/lockfile/pnpm-parser/basic.yaml",
    "fixtures/rules/pnpm12-issue-1035/case/pnpm-lock.yaml",
    "fixtures/test-plan/pnpm-impact/pnpm-lock.yaml",
    "fixtures/test-plan/swift-resolved/fixture/Package.resolved",
    "test-cases/lockfile/npm/fixture/package-lock.json",
    "test-cases/keyed-diff/basic/fixture/before.json",
  ]) {
    check(filePath, withNapi("rust-lockfile"));
  }
  for (const [filePath, expected] of [
    [
      "fixtures/metrics/complexity/example.ts",
      withNapi("rust-actions-rules", "rust-complexity", "rust-postgres", "rust-rule-kernel"),
    ],
    ["fixtures/metrics/crap/ceiling.rs", withNapi("rust-complexity")],
    [
      "fixtures/metrics/duplication/send.ts",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-postgres",
        "rust-rule-kernel",
        "rust-ts-facts",
      ),
    ],
    [
      "test-cases/rules/complexity/fixture/rust-same-line-macros/src/two_macros.rs",
      withNapi("rust-complexity"),
    ],
  ]) {
    check(filePath, expected);
  }
});

test("non-Rust docs keep scope narrow while empty or unreadable inputs fail open", () => {
  assert.deepEqual(
    select(["crates/no-mistakes-lockfile/src/lib.rs", "README.md"]).jobs,
    withNapi("rust-lockfile"),
  );
  assert.deepEqual(
    select(["README.md", "packages/eslint-plugin-no-mistakes/src/index.js"]).jobs,
    NONE,
  );
  assert.equal(select(["README.md"]).rust, false);
  assert.deepEqual(select([]).jobs, ALL);
  const partial = buildGraph([{ name: "no-mistakes", dir: "crates/no-mistakes", deps: [] }]);
  assert.equal(
    selectRustCrates([{ status: "M", path: "crates/no-mistakes/src/lib.rs" }], {
      triggersRust,
      graph: partial,
    }).jobs["rust-lockfile"],
    true,
  );
});

test("Clippy scopes non-Rust crate inputs and shared compile-time fixtures", () => {
  const removed = { status: "D", path: "crates/no-mistakes-lockfile/embedded.json" };
  assert.deepEqual(clippyArgs([removed], { graph }), [
    "--package=no-mistakes",
    "--package=no-mistakes-lockfile",
    "--package=no-mistakes-napi",
  ]);
  const napi = { path: "crates/no-mistakes-napi/src/lib.rs" };
  const sql = { status: "D", path: "fixtures/postgres/erased-visit/walk.sql" };
  assert.ok(clippyArgs([napi, sql], { graph }).includes("--package=no-mistakes-postgres-sql"));
  const benchmark = {
    status: "D",
    path: "fixtures/performance/postgres-annotations/src/entry-00.mts",
  };
  assert.deepEqual(clippyArgs([benchmark], { graph }), ["--package=no-mistakes-napi"]);
  assert.deepEqual(clippyArgs([{ path: "fixtures/unmapped/embedded.txt" }], { graph }), [
    "--workspace",
  ]);
  assert.deepEqual(clippyArgs([{ path: "Cargo.lock" }], { graph }), ["--workspace"]);
});

test("Clippy skips independent lint fixtures and includes external Rust inputs", () => {
  const independent = "test-cases/eslint-snippets/fixture/no-object-mutation-ts-wrappers.ts";
  const rustFixture = "test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts";
  assert.equal(select([independent]).rust, false);
  assert.equal(select([rustFixture]).rust, true);
  assert.deepEqual(clippyArgs([{ path: independent }], { graph }), []);
  const expected = ["--package=no-mistakes", "--package=no-mistakes-napi"];
  assert.deepEqual(clippyArgs([{ path: rustFixture }], { graph }), expected);
  for (const filePath of [
    ".github/scripts/standalone-shards.cjs",
    ".github/scripts/rust-markdown-inputs.txt",
    "docs/cli/diagnostics.md",
  ]) {
    assert.deepEqual(
      clippyArgs(
        [{ path: "crates/no-mistakes-napi/src/lib.rs" }, { status: "D", path: filePath }],
        { graph },
      ),
      expected,
      filePath,
    );
  }
});

test("Clippy scope CLI selects both sides of a Git rename", (t) => {
  const cwd = mkdtempSync(path.join(tmpdir(), "clippy-scope-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  cpSync(path.join(__dirname, "fixtures/clippy-rename"), cwd, { recursive: true });
  const git = (args, input) => {
    const result = spawnSync(
      "git",
      ["-c", "user.name=Scope Test", "-c", "user.email=scope@example.test", ...args],
      { cwd, input, encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    return result.stdout.trim();
  };
  git(["init", "--template="]);
  git(["config", "diff.renames", "true"]);
  const blob = git(["hash-object", "-w", "--stdin"], "embedded bytes");
  const source = "crates/asset-source/embedded.json";
  const target = "crates/asset-target/embedded.json";
  git(["update-index", "--add", "--cacheinfo", `100644,${blob},${source}`]);
  const before = git(["commit-tree", git(["write-tree"]), "-m", "Before"]);
  git(["update-index", "--force-remove", source]);
  git(["update-index", "--add", "--cacheinfo", `100644,${blob},${target}`]);
  const after = git(["commit-tree", git(["write-tree"]), "-p", before, "-m", "After"]);
  assert.match(git(["diff", "--name-status", before, after]), /^R100\s/);
  const result = spawnSync(
    process.execPath,
    [path.join(__dirname, "rust-clippy-scope.cjs"), before, after],
    { cwd, encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(result.stdout.split("\n"), [
    "--package=asset-source",
    "--package=asset-target",
    "--package=source-consumer",
    "--package=target-consumer",
  ]);
});

test("workspace graph failures explain the fallback on stderr and keep stdout parseable", () => {
  const result = spawnSync(
    process.execPath,
    [
      "-e",
      `const { formatScopeOutputs, selectRustCrates } = require("./rust-crate-scope.cjs");
       const selection = selectRustCrates([{ path: "src/lib.rs" }], {
         triggersRust: () => true,
         repoRoot: "does-not-exist-workspace-dir",
       });
       process.stdout.write(formatScopeOutputs(selection));`,
    ],
    { cwd: __dirname, encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, runScopeCli(["--all"]).stdout);
  assert.match(result.stderr, /Could not load the Cargo workspace graph; selecting all crates:/);
  assert.match(result.stderr, /does-not-exist-workspace-dir/);
  assert.doesNotMatch(result.stderr, /import json, pathlib/);
  const clippy = spawnSync(
    process.execPath,
    [
      "-e",
      `const { clippyArgs } = require("./rust-clippy-scope.cjs");
       const options = { repoRoot: "does-not-exist-workspace-dir" };
       for (const path of ["README.md", "crates/no-mistakes/src/lib.rs"]) {
         console.log(JSON.stringify(clippyArgs([{ path }], options)));
       }`,
    ],
    { cwd: __dirname, encoding: "utf8" },
  );
  assert.equal(clippy.status, 0, clippy.stderr);
  assert.equal(clippy.stdout, '[]\n["--workspace"]\n');
  assert.equal(clippy.stderr.match(/selecting all crates/g)?.length, 1);
});

test("rust-pr-scope CLI emits coverage packages and per-crate outputs", () => {
  const lines = (rust, enabled, packages = null, standalone = rust) =>
    [
      `rust=${rust}`,
      `rust-coverage-packages=${JSON.stringify(packages)}`,
      `rust-standalone=${standalone}`,
      ...CRATE_JOBS.map(({ output }) => `${output}=${enabled.includes(output)}`),
      "",
    ].join("\n");
  for (const [args, input, stdout] of [
    [
      [],
      "M\0crates/no-mistakes-lockfile/src/lib.rs\0",
      lines(
        true,
        ["rust-lockfile", "rust-napi"],
        ["no-mistakes", "no-mistakes-lockfile", "no-mistakes-napi"],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes/src/lib.rs\0",
      lines(true, ["rust-napi"], ["no-mistakes", "no-mistakes-napi"]),
    ],
    [
      [],
      "M\0crates/no-mistakes-rules-actions/src/download_integrity/judge.rs\0",
      lines(
        true,
        ["rust-actions-rules", "rust-napi"],
        ["no-mistakes", "no-mistakes-napi", "no-mistakes-rules-actions"],
        false,
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-rules-actions/src/download_integrity/judge.rs\0M\0crates/no-mistakes/src/lib.rs\0",
      lines(
        true,
        ["rust-actions-rules", "rust-napi"],
        ["no-mistakes", "no-mistakes-napi", "no-mistakes-rules-actions"],
      ),
    ],
    [[], "M\0README.md\0", lines(false, [], [])],
    [
      ["--all"],
      "",
      lines(
        true,
        CRATE_JOBS.map(({ output }) => output),
      ),
    ],
  ]) {
    const result = runScopeCli(args, input);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, stdout);
  }
});

test("ci.yml wires crate outputs and tests-gate accepts only explicit crate skips", () => {
  const gateEnv = workflow.jobs["tests-gate"].steps.at(-1).env;
  for (const { job, output, env } of CRATE_JOBS) {
    assert.equal(
      workflow.jobs.changes.outputs[output],
      `\${{ steps.rust-paths.outputs.${output} != 'false' }}`,
    );
    // The merge-queue workspace --lib partitions already run this crate's unit suite.
    const mergeGroupGuard =
      job === "actions-rules-tests" ? "github.event_name != 'merge_group' && " : "";
    assert.equal(
      workflow.jobs[job].if,
      `\${{ !(github.event_name == 'push' && github.ref == 'refs/heads/main') && ${mergeGroupGuard}needs.changes.outputs.rust == 'true' && needs.changes.outputs.${output} == 'true' }}`,
    );
    assert.ok(workflow.jobs["tests-gate"].needs.includes(job), job);
    assert.equal(gateEnv[env], `\${{ needs.changes.outputs.${output} }}`, env);
    const skipped = { changes: { result: "success" }, [job]: { result: "skipped" } };
    assert.equal(runTestsGate(skipped, { [env]: "false" }).status, 0, job);
    for (const v of ["true", "", undefined]) {
      assert.equal(runTestsGate(skipped, v === undefined ? {} : { [env]: v }).status, 1, job);
    }
    for (const r of ["failure", "cancelled"]) {
      assert.equal(
        runTestsGate({ changes: { result: "success" }, [job]: { result: r } }, { [env]: "false" })
          .status,
        1,
      );
    }
  }
  assert.equal(workflow.jobs["tests-gate"].name, "Tests with coverage");
  assert.equal(workflow.jobs["ast-analysis"].name, "AST analysis");
  const contractsStep = workflow.jobs["quality-source"].steps.find(
    ({ name }) => name === "Test parallel CI contracts",
  );
  assert.ok(contractsStep?.run?.includes(".github/scripts/rust-crate-scope.test.cjs"));
});

test("the standalone PR shards can skip only when selection explicitly says so", () => {
  assert.equal(
    workflow.jobs["standalone-pr"].if,
    "${{ github.event_name == 'pull_request' && needs.changes.outputs.rust-standalone == 'true' }}",
  );
  const skipped = { "standalone-pr": { result: "skipped" } };
  assert.equal(runTestsGate(skipped).status, 1);
  assert.equal(runTestsGate(skipped, { STANDALONE_REQUIRED: "false" }).status, 0);
  const failed = { "standalone-pr": { result: "failure" } };
  assert.equal(runTestsGate(failed, { STANDALONE_REQUIRED: "false" }).status, 1);
});

test("the PostgreSQL job runs all four default-feature crate suites", () => {
  const testStep = workflow.jobs["postgres-tests"].steps.at(-1);
  assert.equal(
    testStep.run,
    "cargo test --locked --no-fail-fast -p no-mistakes-ts-analysis -p no-mistakes-postgres-sql -p no-mistakes-postgres-engine -p no-mistakes-postgres-rules",
  );
});

test("repeat cold and warm measurement pushes select all Rust jobs", (t) => {
  const runnerTemp = mkdtempSync(path.join(tmpdir(), "rust-measurement-scope-"));
  t.after(() => rmSync(runnerTemp, { recursive: true, force: true }));
  const { run } = workflow.jobs.changes.steps.find(({ id }) => id === "rust-paths");
  const sqlFixture = "fixtures/postgres/erased-visit/walk.sql";
  const scoped = runScopeCli([], `M\0${sqlFixture}\0`).stdout;
  const full = runScopeCli(["--all"]).stdout;
  assert.notEqual(scoped, full);
  const stub =
    'git() { if [[ "$1" == diff && "$BASE_SHA" != "$HEAD_SHA" ]]; then printf "M\\0%s\\0" "$SCOPE_FIXTURE"; fi; }';
  const warmRef = `ci/warm-build-${artifactFixture.environment.REUSE_BUILD_RUN_ID}`;
  const validation = workflow.jobs["linux-runtime"].steps.find(
    ({ id }) => id === "build-artifact-source",
  );
  assert.ok(validation);
  assert.equal(validation.if, undefined);
  assert.equal(validation.env.GITHUB_TOKEN, "${{ github.token }}");
  const artifactOutput = path.join(runnerTemp, "artifact-output");
  const validated = spawnSync("bash", ["-e", "-c", validation.run], {
    cwd: REPO_ROOT,
    encoding: "utf8",
    env: {
      ...process.env,
      ...artifactFixture.environment,
      ...artifactFixture.warmEnvironment,
      GITHUB_REF: `refs/heads/${warmRef}`,
      COLD_BUILD: "false",
      BASE_SHA: artifactFixture.environment.GITHUB_SHA,
      HEAD_SHA: artifactFixture.environment.GITHUB_SHA,
      GITHUB_OUTPUT: artifactOutput,
      NODE_OPTIONS: `--require=${path.join(REPO_ROOT, "test-cases/build-artifact-source/mock-fetch.cjs")}`,
    },
  });
  assert.equal(validated.status, 0, validated.stderr);
  assert.equal(
    readFileSync(artifactOutput, "utf8"),
    `run_id=${artifactFixture.environment.REUSE_BUILD_RUN_ID}\nreuse=true\n`,
  );
  const empty = runScopeCli().stdout;
  for (const [ref, expected, sameCommit] of [
    ["main", scoped, false],
    ["main", empty, true],
    ["ci/cold-build", full, false],
    [warmRef, full, false],
    [warmRef, full, true],
  ]) {
    const output = path.join(runnerTemp, `${ref.replaceAll("/", "-")}-${sameCommit}`);
    const result = spawnSync("bash", ["-c", `${stub}\n${run}`], {
      cwd: REPO_ROOT,
      encoding: "utf8",
      env: {
        ...process.env,
        BASE_SHA: sameCommit ? artifactFixture.environment.GITHUB_SHA : "a".repeat(40),
        HEAD_SHA: artifactFixture.environment.GITHUB_SHA,
        GITHUB_EVENT_NAME: "push",
        GITHUB_REF_NAME: ref,
        GITHUB_OUTPUT: output,
        RUNNER_TEMP: runnerTemp,
        SCOPE_FIXTURE: sqlFixture,
      },
    });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(readFileSync(output, "utf8"), expected, ref);
  }
});
