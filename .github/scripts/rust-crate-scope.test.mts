// ci-suite: rust-selectors
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import YAML from "yaml";
import { derivePathOwners } from "./rust-path-owners.mts";
import {
  CRATE_JOBS,
  buildGraph,
  expandReverseDeps,
  formatScopeOutputs,
  loadWorkspaceGraph,
  ownersForPath,
  selectRustCrates,
  snapshotOwnersForPath,
} from "./rust-crate-scope.mts";
import { scopeOutput, triggersRust } from "./rust-pr-scope.mts";
import { runTestsGateScript } from "./fixtures/run-tests-gate.mts";
import artifactFixture from "../../test-cases/build-artifact-source/scenarios.json" with { type: "json" };

const REPO_ROOT = path.resolve(import.meta.dirname, "../..");
const graph = loadWorkspaceGraph(REPO_ROOT);
const workflow = YAML.parse(
  readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8"),
);

const jobs = (...on) =>
  Object.fromEntries(CRATE_JOBS.map(({ output }) => [output, on.includes(output)]));
const withNapi = (...selected) => jobs("rust-napi", ...selected);
const actionDependents = ["rust-complexity", "rust-testing-rules", "rust-tsconfig-gate"];
const actionsJobs = withNapi("rust-actions-rules");
const engineJobs = withNapi("rust-actions-rules", ...actionDependents);
const topologyJobs = withNapi("rust-workflow-topology", "rust-actions-rules", ...actionDependents);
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
  spawnSync(process.execPath, [path.join(import.meta.dirname, "rust-pr-scope.mts"), ...args], {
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
const gateEnvironment = (results, extraEnv) => ({
  ...gateBaseEnv,
  RESULTS: JSON.stringify(results),
  ...extraEnv,
});
const runTestsGate = (results, extraEnv = {}) =>
  runTestsGateScript(gateEnvironment(results, extraEnv));
const runTestsGateCli = (results, extraEnv = {}) =>
  spawnSync(process.execPath, [path.join(import.meta.dirname, "tests-gate.mts")], {
    encoding: "utf8",
    env: gateEnvironment(results, extraEnv),
  });
const scopeFor = (...paths) => scopeOutput(paths.map((path) => ({ status: "M", path })));
const fullScope = () => scopeOutput(null, { all: true });
test("Actions rule edits with rule fixtures skip no-mistakes-core", () => {
  const selection = select([
    "crates/no-mistakes-rules-actions/src/docker_host_ports/publish.rs",
    "test-cases/rules/github-actions-docker-host-ports/fixture/matrix/.github/workflows/preview.yml",
    "test-cases/rules/docker-build-secrets/fixture/script-dir/kit/pack.sh",
  ]);
  assert.equal(selection.all, false);
  assert.deepEqual([...selection.selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
    "no-mistakes-register-ops",
    "no-mistakes-rules-actions",
  ]);
});

test("cross-crate path imports retain their nested module owners", () => {
  const members = [
    { dir: "test-cases/standalone-shards/nested/host", name: "host", deps: [] },
    { dir: "test-cases/standalone-shards/nested/adapter", name: "adapter", deps: [] },
  ];
  const fixture = buildGraph(members);
  const children = ["rules/check.rs", "special.rs", "alternate.rs", "rules/conditional.rs"].map(
    (file) => `${members[1].dir}/src/${file}`,
  );
  for (const opts of [{}, { targetPaths: children }]) {
    fixture.pathOwners = derivePathOwners(REPO_ROOT, fixture, expandReverseDeps, opts);
    assert.deepEqual(
      children.map((file) => ownersForPath(file, fixture)),
      children.map(() => ["adapter", "host"]),
    );
  }
});

for (const relative of ["actions/shell_compatibility.rs", "queues/transaction.rs"]) {
  test(`nested registration module selects facade tests without core for ${relative}`, () => {
    const file = `crates/no-mistakes-register-ops/src/${relative}`;
    const expected = ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-ops"];
    assert.deepEqual([...select([file]).selectedCrates].sort(), expected);
    const pathOwners = derivePathOwners(REPO_ROOT, graph, expandReverseDeps, {
      targetPaths: [file],
    });
    const scoped = selectRustCrates([{ status: "M", path: file }], {
      triggersRust,
      graph: { ...graph, pathOwners },
    });
    assert.deepEqual([...scoped.selectedCrates].sort(), expected);
  });
}

test("split rule edits run the facade contracts without rebuilding core tests", () => {
  for (const name of ["actions", "quality", "queues", "tsconfig-gate"]) {
    const member = `no-mistakes-rules-${name}`;
    const expected =
      name === "quality"
        ? ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-quality", member]
        : ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-ops", member];
    const { selectedCrates } = select([`crates/${member}/src/lib.rs`]);
    assert.deepEqual([...selectedCrates].sort(), expected);
  }
  const { selectedCrates } = select([
    "crates/no-mistakes-rules-quality/tests/snapshots/package_json_export_target_prefix.snap",
  ]);
  assert.deepEqual([...selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
    "no-mistakes-register-quality",
    "no-mistakes-rules-quality",
  ]);
});
test("local Rust test plans cover all workspace libraries with unit tests", () => {
  const config = YAML.parse(readFileSync(path.join(REPO_ROOT, ".no-mistakes.yml"), "utf8"));
  // The facade disables its library test harness and registers integration suites instead.
  const libraries = graph.members
    .map(({ dir }) => dir)
    .filter((dir) => dir !== "crates/no-mistakes-cli");
  assert.deepEqual(config.tests.rust.packages.toSorted(), libraries.toSorted());
});

test("literal check command includes name tracked files", () => {
  const config = YAML.parse(readFileSync(path.join(REPO_ROOT, ".no-mistakes.yml"), "utf8"));
  const listing = spawnSync("git", ["ls-files", "-z"], {
    cwd: REPO_ROOT,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  assert.equal(listing.status, 0, listing.error?.message ?? listing.stderr);
  const tracked = new Set(listing.stdout.split("\0").filter(Boolean));
  const missing = config.checks.commands.flatMap(({ name, include = [] }) =>
    include
      .filter((entry) => !/[*?{\[]/.test(entry) && !tracked.has(entry))
      .map((entry) => ({ name, entry })),
  );
  assert.deepEqual(missing, []);
});

test("local Rust validation runs both Actions packages for parser changes", () => {
  const config = YAML.parse(readFileSync(path.join(REPO_ROOT, ".no-mistakes.yml"), "utf8"));
  const validation = config.checks.commands.find(
    ({ name }) => name === "rust-actions-rules-validation",
  );
  assert.deepEqual(validation.command, [
    "cargo",
    "test",
    "--locked",
    "-p",
    "no-mistakes-actions-engine",
    "-p",
    "no-mistakes-rules-actions",
  ]);
});

test("workspace graph loads Cargo manifests and transitive reverse dependencies", () => {
  const expectedMembers =
    "no-mistakes no-mistakes-core no-mistakes-napi no-mistakes-lockfile no-mistakes-invocation no-mistakes-metrics no-mistakes-rules-quality no-mistakes-register-quality no-mistakes-coverage no-mistakes-rule-kernel no-mistakes-config no-mistakes-queue-engine no-mistakes-rules-queues no-mistakes-testing-engine no-mistakes-rules-testing no-mistakes-register-testing no-mistakes-rules-graph-policy no-mistakes-rules-web no-mistakes-test-plan no-mistakes-playwright no-mistakes-impacted-checks no-mistakes-rules-tsconfig-gate no-mistakes-workflow-topology no-mistakes-dynamodb-engine no-mistakes-ts-facts no-mistakes-register-postgres no-mistakes-register-ops";
  for (const m of expectedMembers.split(" ")) assert.ok(graph.names.has(m), m);
  for (const { dir } of graph.members) assert.match(dir, /^crates\//);
  const fromCoverage = expandReverseDeps(["no-mistakes-coverage"], graph);
  assert.ok(fromCoverage.has("no-mistakes-rules-quality") && fromCoverage.has("no-mistakes"));
  assert.ok(fromCoverage.has("no-mistakes-rules-testing"));
  assert.ok(!fromCoverage.has("no-mistakes-lockfile"));
  const fromQuality = expandReverseDeps(["no-mistakes-rules-quality"], graph);
  assert.ok(!fromQuality.has("no-mistakes-rules-testing"));
  const fromInvocation = expandReverseDeps(["no-mistakes-invocation"], graph);
  assert.ok(fromInvocation.has("no-mistakes-lockfile") && fromInvocation.has("no-mistakes"));
  assert.ok(!fromInvocation.has("no-mistakes-coverage"));
  const fromPostgresRules = expandReverseDeps(["no-mistakes-postgres-rules"], graph);
  assert.ok(
    fromPostgresRules.has("no-mistakes-register-postgres") && fromPostgresRules.has("no-mistakes"),
  );
  assert.ok(!fromPostgresRules.has("no-mistakes-core"));
});

test("leaf crate and no-mistakes changes select crates plus transitive reverse dependencies", () => {
  for (const [filePath, expected] of [
    ["crates/no-mistakes-lockfile/src/lib.rs", withNapi("rust-lockfile")],
    ["crates/no-mistakes-actions-engine/src/command_lex.rs", engineJobs],
    ["crates/no-mistakes-actions-engine/src/shell_words.rs", engineJobs],
    ["crates/no-mistakes-rules-actions/src/download_integrity.rs", actionsJobs],
    ["crates/no-mistakes-rules-actions/src/shell_compatibility/bash.rs", actionsJobs],
    [
      "crates/no-mistakes-invocation/src/invocation.rs",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-invocation",
        "rust-lockfile",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
        "rust-rule-kernel",
        "rust-ts-facts",
      ),
    ],
    [
      "crates/no-mistakes-coverage/src/lib.rs",
      withNapi("rust-complexity", "rust-coverage", "rust-testing-rules"),
    ],
    ["crates/no-mistakes-metrics/src/lib.rs", withNapi("rust-complexity")],
    [
      "crates/no-mistakes-ts-facts/src/ast.rs",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
        "rust-rule-kernel",
        "rust-ts-facts",
      ),
    ],
    [
      "crates/no-mistakes-rule-kernel/src/lib.rs",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
        "rust-rule-kernel",
      ),
    ],
    ["crates/no-mistakes-config/src/lib.rs", withNapi("rust-rule-kernel")],
    ["crates/no-mistakes-queue-engine/src/priority_mix.rs", withNapi("rust-queues-rules")],
    [
      "crates/no-mistakes-rules-queues/src/queue_rate_limit_error_delay/mod.rs",
      withNapi("rust-queues-rules"),
    ],
    [
      "crates/no-mistakes-testing-engine/src/vitest_project_merge.rs",
      withNapi("rust-testing-rules"),
    ],
    ["crates/no-mistakes-rules-testing/src/lib.rs", withNapi("rust-testing-rules")],
    [
      "crates/no-mistakes-rules-testing/tests/fixtures/coverage_patch/patch_ranges.lcov",
      withNapi("rust-testing-rules"),
    ],
    ["crates/no-mistakes-playwright/src/lib.rs", withNapi("rust-playwright")],
    ["crates/no-mistakes-impacted-checks/src/generic.rs", withNapi("rust-impacted-checks")],
    ["crates/no-mistakes-rules-tsconfig-gate/src/lib.rs", withNapi("rust-tsconfig-gate")],
    ["crates/no-mistakes-workflow-topology/src/lib.rs", topologyJobs],
    ["crates/no-mistakes-dynamodb-engine/src/lib.rs", withNapi("rust-dynamodb")],
    ["crates/no-mistakes-napi/src/lib.rs", withNapi()],
    ["crates/no-mistakes-postgres-sql/src/lib.rs", withNapi("rust-complexity", "rust-postgres")],
    ["crates/no-mistakes-postgres-engine/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes-postgres-rules/src/lib.rs", withNapi("rust-postgres")],
    ["crates/no-mistakes-register-postgres/src/lib.rs", withNapi()],
    ["crates/no-mistakes-register-ops/src/lib.rs", withNapi()],
    [
      "crates/no-mistakes-ts-analysis/src/lib.rs",
      withNapi("rust-complexity", "rust-playwright", "rust-postgres", "rust-queues-rules"),
    ],
    ["crates/no-mistakes/src/lib.rs", withNapi()],
    [
      "crates/no-mistakes-cli/tests/common/saved_fixture.rs",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-invocation",
        "rust-lockfile",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
        "rust-rule-kernel",
        "rust-ts-facts",
      ),
    ],
  ]) {
    check(filePath, expected);
  }
  assert.deepEqual([...select(["crates/no-mistakes-cli/src/main.rs"]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
  ]);
  assert.deepEqual(
    [...select(["crates/no-mistakes-register-postgres/src/lib.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-postgres"],
  );
  assert.deepEqual(
    [...select(["crates/no-mistakes-register-ops/src/lib.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-ops"],
  );
  assert.deepEqual([...select(["crates/no-mistakes/src/lib.rs"]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-napi",
    "no-mistakes-register-ops",
    "no-mistakes-register-postgres",
    "no-mistakes-register-quality",
    "no-mistakes-register-testing",
    "no-mistakes-rules-graph-policy",
    "no-mistakes-rules-web",
    "no-mistakes-test-plan",
  ]);
  assert.deepEqual([...select(["crates/no-mistakes-test-plan/src/lib.rs"]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
    "no-mistakes-test-plan",
  ]);
  assert.deepEqual(
    [...select(["crates/no-mistakes-test-plan/src/plan/global_config.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(
    [...select(["crates/no-mistakes-test-plan/src/task_inputs/compile.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(
    [...select(["crates/no-mistakes-test-plan/src/configured_plan.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(
    [
      ...select(["crates/no-mistakes-test-plan/src/configured_plan/native_fallback.rs"])
        .selectedCrates,
    ].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(
    [...select(["crates/no-mistakes-test-plan/src/prepared_plan.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(
    [...select(["crates/no-mistakes-test-plan/src/changed_files.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-test-plan"],
  );
  assert.deepEqual(select(["crates/no-mistakes-test-plan/src/lib.rs"]).jobs, withNapi());
  assert.deepEqual(
    [...select(["crates/no-mistakes-register-quality/src/lib.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-quality"],
  );
  assert.deepEqual(select(["crates/no-mistakes-register-quality/src/lib.rs"]).jobs, withNapi());
  assert.deepEqual(
    [...select(["crates/no-mistakes-register-testing/src/lib.rs"]).selectedCrates].sort(),
    ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-testing"],
  );
  assert.deepEqual(select(["crates/no-mistakes-register-testing/src/lib.rs"]).jobs, withNapi());
});

test("workspace inputs, shared fixtures, and unknown paths fail open to every crate", () => {
  const failOpenPaths =
    "Cargo.toml Cargo.lock rust-toolchain.toml .cargo/config.toml .github/workflows/ci.yml .github/scripts/rust-crate-scope.mts .github/scripts/rust-path-owners.mts packages/no-mistakes/index.js docs/rules/example.md crates/AGENTS.md crates/no-mistakes/fixtures/ts-resolver/case/index.ts fixtures/unmapped/embedded.txt test-cases/shared-unmapped/fixture.ts";
  for (const filePath of failOpenPaths.split(" ")) check(filePath, ALL, true);
  check(
    "fixtures/check-runner/empty/file.ts",
    withNapi(
      "rust-actions-rules",
      "rust-complexity",
      "rust-dynamodb",
      "rust-impacted-checks",
      "rust-invocation",
      "rust-lockfile",
      "rust-postgres",
      "rust-queues-rules",
      "rust-testing-rules",
      "rust-playwright",
      "rust-tsconfig-gate",
      "rust-workflow-topology",
      "rust-rule-kernel",
      "rust-ts-facts",
    ),
  );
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
    const snapshot = `crates/no-mistakes-cli/tests/common/snapshots/postgres_positional_suffixes_${kind}.snap`;
    check(snapshot, withNapi("rust-postgres"));
  }
  check(
    "fixtures/coverage/standard_records.lcov",
    withNapi("rust-complexity", "rust-coverage", "rust-testing-rules"),
  );
  check(
    "fixtures/invocation/deadline-json/unicode.json",
    withNapi(
      "rust-actions-rules",
      "rust-complexity",
      "rust-dynamodb",
      "rust-impacted-checks",
      "rust-invocation",
      "rust-lockfile",
      "rust-postgres",
      "rust-queues-rules",
      "rust-testing-rules",
      "rust-playwright",
      "rust-tsconfig-gate",
      "rust-workflow-topology",
      "rust-rule-kernel",
      "rust-ts-facts",
    ),
  );
  check(
    "test-cases/rules/github-actions-action-input-policy/fixture/violations/.github/workflows/widgets.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-checkout-credentials/fixture/3304-uses/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-composite-step-schema/fixture/fail/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-docker-host-ports/fixture/fail/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-download-integrity/fixture/helpers/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-action-timeout-pair/fixture/fail-step/.github/workflows/ci.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-cache-key-policy/fixture/broad-hash/.github/workflows/cache.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-cache-setup-policy/fixture/workflows/.github/workflows/steps.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-env-policy/fixture/violations/.github/workflows/ci.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-job-permissions/fixture/fail/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-job-timeouts/fixture/step-sum/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-local-action-checkout/fixture/unit/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-no-insta-snapshot-updates/fixture/demo/.github/workflows/check.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-no-poll-wait-job/fixture/report/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-no-required-pr-path-filters/fixture/.github/workflows/required.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-max-inline-script-lines/fixture/boundary/.no-mistakes.yml",
    actionsJobs,
  );
  check("test-cases/rules/github-actions-pinned-hash/fixture/fail/.no-mistakes.yml", engineJobs);
  check(
    "test-cases/rules/github-actions-pr-diff-range/fixture/report/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-reusable-workflow-permissions/configs/default.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-run-command-policy/fixture/reported/.github/workflows/ci.yml",
    actionsJobs,
  );
  check("test-cases/rules/github-actions-runner-policy/configs/matrix-scalars.yml", actionsJobs);
  check(
    "test-cases/rules/github-actions-script-expressions/fixture/pass/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-step-timeouts/fixture/missing/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-test-timeout-literals/fixture/fail/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-vitest-project-selection/fixture/fail/.no-mistakes.yml",
    actionsJobs,
  );
  check(
    "test-cases/rules/github-actions-workflow-script-paths/fixture/reported/.no-mistakes.yml",
    actionsJobs,
  );
  check("test-cases/rules/shell-compatibility/fixture/check.yml", actionsJobs);
  check("fixtures/shell-compatibility/bash-region-coverage/declare-global-array.sh", actionsJobs);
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
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
        "rust-rule-kernel",
      ),
    ],
    ["fixtures/metrics/crap/ceiling.rs", withNapi("rust-complexity")],
    [
      "fixtures/metrics/duplication/send.ts",
      withNapi(
        "rust-actions-rules",
        "rust-complexity",
        "rust-dynamodb",
        "rust-impacted-checks",
        "rust-postgres",
        "rust-queues-rules",
        "rust-testing-rules",
        "rust-playwright",
        "rust-tsconfig-gate",
        "rust-workflow-topology",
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
    select(["README.md", "packages/eslint-plugin-no-mistakes/src/rules/example.js"]).jobs,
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

test("selectRustCrates skips independent lint fixtures and includes Rust-owned ones", () => {
  const independent = "test-cases/eslint-snippets/fixture/no-object-mutation-ts-wrappers.ts";
  const rustFixture = "test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts";
  assert.equal(select([independent]).rust, false);
  assert.equal(select([rustFixture]).rust, true);
});

test("workspace graph failures explain the fallback on stderr and keep stdout parseable", () => {
  const result = spawnSync(
    process.execPath,
    [
      "-e",
      `const { formatScopeOutputs, selectRustCrates } = require("./rust-crate-scope.mts");
       const selection = selectRustCrates([{ path: "src/lib.rs" }], {
         triggersRust: () => true,
         repoRoot: "does-not-exist-workspace-dir",
       });
       process.stdout.write(formatScopeOutputs(selection));`,
    ],
    { cwd: import.meta.dirname, encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(`${result.stdout}native=true\n`, fullScope());
  assert.match(result.stderr, /Could not load the Cargo workspace graph; selecting all crates:/);
  assert.match(result.stderr, /does-not-exist-workspace-dir/);
  assert.doesNotMatch(result.stderr, /import json, pathlib/);
});

test("a non-source change keeps JS consumers for an otherwise internal Rust PR", () => {
  const rust = "M\0crates/no-mistakes-queue-engine/src/priority_mix.rs\0";
  const stdout = scopeFor("crates/no-mistakes-queue-engine/src/priority_mix.rs", "README.md");
  assert.match(stdout, /^rust-queues-rules=true$/m);
  assert.doesNotMatch(stdout, /^internal-rust=/m);
});

test("rust-pr-scope CLI emits coverage packages and per-crate outputs", () => {
  const lines = (rust, enabled, packages = null, native = false) =>
    [
      `rust=${rust}`,
      `rust-coverage-packages=${JSON.stringify(packages)}`,
      ...CRATE_JOBS.map(({ output }) => `${output}=${enabled.includes(output)}`),
      `native=${native}`,
      "",
    ].join("\n");
  for (const [args, input, stdout] of [
    [
      [],
      "M\0crates/no-mistakes-lockfile/src/lib.rs\0",
      lines(
        true,
        ["rust-lockfile", "rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-core",
          "no-mistakes-lockfile",
          "no-mistakes-napi",
          "no-mistakes-register-ops",
          "no-mistakes-register-postgres",
          "no-mistakes-register-quality",
          "no-mistakes-register-testing",
          "no-mistakes-rules-graph-policy",
          "no-mistakes-rules-web",
          "no-mistakes-test-plan",
        ],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes/src/lib.rs\0",
      lines(
        true,
        ["rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-core",
          "no-mistakes-napi",
          "no-mistakes-register-ops",
          "no-mistakes-register-postgres",
          "no-mistakes-register-quality",
          "no-mistakes-register-testing",
          "no-mistakes-rules-graph-policy",
          "no-mistakes-rules-web",
          "no-mistakes-test-plan",
        ],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-rules-actions/src/download_integrity/judge.rs\0",
      lines(
        true,
        ["rust-actions-rules", "rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-napi",
          "no-mistakes-register-ops",
          "no-mistakes-rules-actions",
        ],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-queue-engine/src/priority_mix.rs\0",
      lines(
        true,
        ["rust-queues-rules", "rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-core",
          "no-mistakes-napi",
          "no-mistakes-queue-engine",
          "no-mistakes-register-ops",
          "no-mistakes-register-postgres",
          "no-mistakes-register-quality",
          "no-mistakes-register-testing",
          "no-mistakes-rules-graph-policy",
          "no-mistakes-rules-web",
          "no-mistakes-test-plan",
        ],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-rules-actions/src/download_integrity/judge.rs\0M\0crates/no-mistakes/src/lib.rs\0",
      lines(
        true,
        ["rust-actions-rules", "rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-core",
          "no-mistakes-napi",
          "no-mistakes-register-ops",
          "no-mistakes-register-postgres",
          "no-mistakes-register-quality",
          "no-mistakes-register-testing",
          "no-mistakes-rules-actions",
          "no-mistakes-rules-graph-policy",
          "no-mistakes-rules-web",
          "no-mistakes-test-plan",
        ],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-rules-queues/src/queue_rate_limit_error_delay/mod.rs\0",
      lines(
        true,
        ["rust-queues-rules", "rust-napi"],
        ["no-mistakes", "no-mistakes-napi", "no-mistakes-register-ops", "no-mistakes-rules-queues"],
      ),
    ],
    [
      [],
      "M\0crates/no-mistakes-playwright/src/nextjs_no_api_routes.rs\0",
      lines(
        true,
        ["rust-playwright", "rust-napi"],
        [
          "no-mistakes",
          "no-mistakes-core",
          "no-mistakes-napi",
          "no-mistakes-playwright",
          "no-mistakes-register-ops",
          "no-mistakes-register-postgres",
          "no-mistakes-register-quality",
          "no-mistakes-register-testing",
          "no-mistakes-rules-graph-policy",
          "no-mistakes-rules-web",
          "no-mistakes-test-plan",
        ],
      ),
    ],
    [[], "M\0README.md\0", lines(false, [], [], false)],
    [
      ["--all"],
      "",
      lines(
        true,
        CRATE_JOBS.map(({ output }) => output),
        null,
        true,
      ),
    ],
  ]) {
    const internal =
      input.includes("crates/no-mistakes-queue-engine/") ||
      input.includes("crates/no-mistakes-rules-queues/") ||
      input.includes("crates/no-mistakes-playwright/");
    const prefixed = input ? "shadow=false\n" + stdout : stdout;
    const expected = internal ? "internal-rust=true\n" + prefixed : prefixed;
    // One real CLI run per mode: a diff on stdin, and --all.
    if (args.includes("--all") || input === "M\0crates/no-mistakes-lockfile/src/lib.rs\0") {
      const result = runScopeCli(args, input);
      assert.equal(result.status, 0, result.stderr);
      assert.equal(result.stdout, expected);
      continue;
    }
    const changed = input.split("\0").filter((field) => field && field !== "M");
    assert.equal(scopeFor(...changed), expected);
  }
});

test("ci.yml wires crate outputs and tests-gate accepts only explicit crate skips", () => {
  const gateEnv = workflow.jobs["tests-gate"].steps.at(-1).env;
  const crateEnvs = CRATE_JOBS.filter(({ job }) => job === "crate-tests").map(({ env }) => env);
  const allCrateFalse = Object.fromEntries(crateEnvs.map((name) => [name, "false"]));
  const crateJob = workflow.jobs["crate-tests"];
  assert.equal(crateJob.strategy["fail-fast"], false);
  assert.deepEqual(crateJob.strategy.matrix, { group: ["analysis", "rules"] });
  const cacheStep = crateJob.steps.find(({ name }) => name === "Cache Linux runtime artifacts");
  assert.equal(cacheStep?.with?.["shared-key"], "linux-runtime-v1");
  assert.equal(cacheStep?.with?.["cache-workspace-crates"], false);
  assert.equal(
    crateJob.steps
      .map(({ id }) => id)
      .filter(Boolean)
      .join(","),
    "ts-facts,invocation,rules-crates,postgres",
  );
  const rulesCratesStep = crateJob.steps.find(({ id }) => id === "rules-crates");
  assert.ok(rulesCratesStep, "rules-crates");
  assert.equal(rulesCratesStep.run, "node .github/scripts/rust-crate-tests.mts");
  assert.equal(rulesCratesStep.env?.GITHUB_EVENT_NAME, "${{ github.event_name }}");
  for (const { job, stepId, output, env } of CRATE_JOBS) {
    assert.equal(
      workflow.jobs.changes.outputs[output],
      `\${{ steps.rust-paths.outputs.${output} != 'false' }}`,
    );
    // The merge-queue workspace --lib partitions already run this crate's unit suite.
    const mergeGroupGuard =
      stepId === "actions-rules" ? "github.event_name != 'merge_group' && " : "";
    if (job === "napi-tests") {
      assert.equal(
        workflow.jobs[job].if,
        `\${{ !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.rust == 'true' && needs.changes.outputs.${output} == 'true' }}`,
      );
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
    } else {
      assert.ok(
        crateJob.if.includes(`${mergeGroupGuard}needs.changes.outputs.${output} == 'true'`),
        output,
      );
      // A step naming a group outside the matrix would never run.
      const group = ["ts-facts", "postgres"].includes(stepId) ? "analysis" : "rules";
      assert.ok(crateJob.strategy.matrix.group.includes(group), group);
      if (["ts-facts", "postgres", "invocation"].includes(stepId)) {
        const step = crateJob.steps.find(({ id }) => id === stepId);
        assert.ok(step, stepId);
        assert.equal(
          step.if,
          `\${{ !cancelled() && matrix.group == '${group}' && ${mergeGroupGuard}needs.changes.outputs.${output} == 'true' }}`,
        );
      } else {
        assert.ok(
          rulesCratesStep.if.includes(
            `${mergeGroupGuard}needs.changes.outputs.${output} == 'true'`,
          ),
          `rules-crates if must check ${output}`,
        );
        assert.equal(
          rulesCratesStep.env?.[env],
          `\${{ needs.changes.outputs.${output} }}`,
          `rules-crates env must pass ${env}`,
        );
      }
      const skipped = { changes: { result: "success" }, "crate-tests": { result: "skipped" } };
      assert.equal(runTestsGate(skipped, allCrateFalse).status, 0, stepId);
      for (const v of ["true", "", undefined]) {
        const extra = { ...allCrateFalse };
        if (v === undefined) delete extra[env];
        else extra[env] = v;
        assert.equal(runTestsGate(skipped, extra).status, 1, `${stepId}=${v}`);
      }
      for (const r of ["failure", "cancelled"]) {
        assert.equal(
          runTestsGate(
            { changes: { result: "success" }, "crate-tests": { result: r } },
            allCrateFalse,
          ).status,
          1,
        );
      }
    }
    assert.ok(workflow.jobs["tests-gate"].needs.includes(job), job);
    assert.equal(gateEnv[env], `\${{ needs.changes.outputs.${output} }}`, env);
  }
  assert.equal(workflow.jobs["tests-gate"].name, "Tests with coverage");
  assert.equal(workflow.jobs["ast-analysis"].name, "AST analysis");
  const scriptsStep = workflow.jobs["quality-source"].steps.find(
    ({ name }) => name === "Test GitHub scripts",
  );
  assert.match(
    scriptsStep?.run ?? "",
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
});

test("the coverage gate has no standalone library job to wait for or skip", () => {
  assert.equal(workflow.jobs["standalone-pr"], undefined);
  assert.equal(workflow.jobs.changes.outputs["rust-standalone"], undefined);
  assert.equal(runTestsGateCli({ changes: { result: "success" } }).status, 0);
  const stale = { "standalone-pr": { result: "skipped" } };
  const rejected = runTestsGateCli(stale, { RUST_REQUIRED: "true" });
  assert.equal(rejected.status, 1);
  assert.match(rejected.stderr, /^standalone-pr: skipped$/m);
});

test("the PostgreSQL step runs all four default-feature crate suites", () => {
  const testStep = workflow.jobs["crate-tests"].steps.find(({ id }) => id === "postgres");
  assert.equal(
    testStep.run,
    "cargo test --locked --no-fail-fast -p no-mistakes-ts-analysis -p no-mistakes-postgres-sql -p no-mistakes-postgres-engine -p no-mistakes-postgres-rules",
  );
});

test("CRATE_JOBS matches ci.yml step package flags and covers all non-core workspace crates", () => {
  const coveredCrates = new Set();
  for (const { job, stepId, crates } of CRATE_JOBS) {
    for (const crate of crates) coveredCrates.add(crate);
    if (job === "napi-tests" || ["ts-facts", "postgres", "invocation"].includes(stepId)) {
      const step =
        job === "napi-tests"
          ? workflow.jobs[job].steps.find(({ name }) => name === "Test the N-API crate")
          : workflow.jobs[job].steps.find(({ id }) => id === stepId);
      assert.ok(step, `${job}/${stepId}`);
      const stepPackages = [
        ...new Set([...step.run.matchAll(/-p\s+([a-zA-Z0-9_-]+)/g)].map((m) => m[1])),
      ];
      assert.deepEqual(stepPackages.sort(), [...crates].sort(), `${job}/${stepId}`);
    }
  }
  const nonCore = [...graph.names]
    .filter(
      (name) =>
        name !== "no-mistakes" &&
        name !== "no-mistakes-core" &&
        name !== "no-mistakes-rules-graph-policy" &&
        name !== "no-mistakes-rules-web" &&
        name !== "no-mistakes-test-plan" &&
        !name.startsWith("no-mistakes-register-"),
    )
    .sort();
  assert.deepEqual([...coveredCrates].sort(), nonCore);
});

test("main and measurement pushes select all Rust jobs", (t) => {
  const runnerTemp = mkdtempSync(path.join(tmpdir(), "rust-measurement-scope-"));
  t.after(() => rmSync(runnerTemp, { recursive: true, force: true }));
  const { run } = workflow.jobs.changes.steps.find(({ id }) => id === "rust-paths");
  const sqlFixture = "fixtures/postgres/erased-visit/walk.sql";
  const scoped = scopeOutput([{ status: "M", path: sqlFixture }]);
  const full = fullScope();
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
  for (const [ref, expected, sameCommit] of [
    ["main", full, false],
    ["main", full, true],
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

// Merge-queue Rust scope (issue #5697); see docs/development/ci-builds.md.
{
  const workflows = path.join(import.meta.dirname, "../workflows");
  const queueCi = YAML.parse(readFileSync(path.join(workflows, "ci.yml"), "utf8"));
  const backstop = YAML.parse(readFileSync(path.join(workflows, "rust-backstop.yml"), "utf8"));
  const event = JSON.parse(
    readFileSync(
      path.join(import.meta.dirname, "fixtures/merge-group/checks-requested.json"),
      "utf8",
    ),
  );
  const step = (job, name) => job.steps.find((candidate) => candidate.name === name);
  const select = (...paths) =>
    selectRustCrates(
      paths.map((file) => ({ status: "M", path: file })),
      { triggersRust },
    );

  test("the saved merge_group payload carries the base commit the workflow reads", () => {
    assert.match(event.merge_group.base_sha, /^[0-9a-f]{40}$/);
    const diffBase = step(queueCi.jobs.changes, "Resolve diff base");
    assert.equal(diffBase.env.MERGE_GROUP_BASE_SHA, "${{ github.event.merge_group.base_sha }}");
    assert.match(diffBase.run, /--merge-group-base "\$MERGE_GROUP_BASE_SHA"/);
    assert.equal(
      step(queueCi.jobs.changes, "Check Rust paths").env.BASE_SHA,
      "${{ steps.diff-base.outputs.rust-base-sha }}",
    );
    // Only the Rust scope narrows; the other path scopes keep the empty merge-group base.
    for (const name of ["Check timeout-policy browser paths", "Check docs-only paths"])
      assert.equal(
        step(queueCi.jobs.changes, name).env.BASE_SHA,
        "${{ steps.diff-base.outputs.base-sha }}",
      );
  });

  test("a merge group that changes one leaf crate selects it and its reverse dependencies only", () => {
    const selection = select("crates/no-mistakes-lockfile/src/lib.rs");
    assert.equal(selection.all, false);
    assert.ok(selection.selectedCrates.has("no-mistakes-lockfile"));
    assert.ok(selection.selectedCrates.has("no-mistakes"));
    assert.ok(!selection.selectedCrates.has("no-mistakes-postgres-sql"));
    const outputs = formatScopeOutputs(selection);
    assert.match(outputs, /^rust-coverage-packages=\[.*"no-mistakes-lockfile".*\]$/m);
  });

  for (const file of [
    "Cargo.lock",
    "Cargo.toml",
    "rust-toolchain.toml",
    ".cargo/config.toml",
    ".github/workflows/ci.yml",
    ".github/scripts/rust-crate-scope.mts",
    ".github/actions/start-test-postgres/action.yml",
  ]) {
    test(`a merge group touching ${file} runs the whole workspace`, () => {
      const selection = select("crates/no-mistakes-lockfile/src/lib.rs", file);
      assert.equal(selection.rust, true);
      assert.equal(selection.all, true);
      assert.match(formatScopeOutputs(selection), /^rust-coverage-packages=null$/m);
    });
  }

  test("a merge group of independent inputs skips the Rust test jobs", () => {
    const selection = select("packages/eslint-plugin-no-mistakes/README.md", "README.md");
    assert.equal(selection.rust, false);
    assert.match(formatScopeOutputs(selection), /^rust=false$/m);
  });

  test("the merge-queue matrix builds selected packages once per group and runs weighted archive shards", () => {
    const libBuild = queueCi.jobs["rust-tests-merge-group-build"];
    const intBuild = queueCi.jobs["rust-tests-merge-group-build-integration"];
    assert.equal(
      libBuild.env.COVERAGE_PACKAGES,
      "${{ needs.changes.outputs.rust-coverage-packages }}",
    );
    assert.equal(
      intBuild.env.COVERAGE_PACKAGES,
      "${{ needs.changes.outputs.rust-coverage-packages }}",
    );
    assert.equal(intBuild.env.MERGE_QUEUE_GROUP, "integration");
    assert.match(
      step(libBuild, "Build and archive merge-queue Rust tests").run,
      /rust-merge-queue-shards\.mts archive target\/merge-queue-bundle/,
    );
    assert.match(
      step(intBuild, "Build and archive merge-queue Rust tests").run,
      /rust-merge-queue-shards\.mts archive target\/merge-queue-bundle/,
    );
    const libRun = step(queueCi.jobs["rust-tests-merge-group"], "Run Rust tests");
    const intRun = step(queueCi.jobs["rust-tests-merge-group-integration"], "Run Rust tests");
    assert.equal(libRun.env.MERGE_QUEUE_GROUP, "lib");
    assert.equal(intRun.env.MERGE_QUEUE_GROUP, "integration");
    assert.match(
      libRun.run,
      /rust-merge-queue-shards\.mts shard target\/merge-queue-bundle \$\{\{ matrix\.shard \}\} 4/,
    );
    assert.match(
      intRun.run,
      /rust-merge-queue-shards\.mts shard target\/merge-queue-bundle \$\{\{ matrix\.shard \}\} 6/,
    );
    const shardsScript = readFileSync(
      path.join(import.meta.dirname, "rust-merge-queue-shards.mts"),
      "utf8",
    );
    assert.match(shardsScript, /hasTestTargets/);
    assert.match(shardsScript, /--no-tests/);
  });

  test("the push backstop builds and runs the same archive shards over the whole workspace", () => {
    assert.deepEqual(Object.keys(backstop.on).sort(), ["push", "workflow_dispatch"]);
    assert.deepEqual(backstop.on.push.branches, ["main"]);
    assert.ok(backstop.on.push.paths.includes("crates/**"));
    assert.equal(
      backstop.concurrency.group,
      "rust-backstop-${{ github.event_name == 'workflow_dispatch' && format('dispatch-{0}', github.run_id) || github.ref }}",
    );
    for (const [buildId, shardsId, queueShardsId, total] of [
      ["rust-tests-build", "rust-tests", "rust-tests-merge-group", 4],
      [
        "rust-tests-build-integration",
        "rust-tests-integration",
        "rust-tests-merge-group-integration",
        6,
      ],
    ]) {
      const build = backstop.jobs[buildId];
      assert.equal(
        step(build, "Cache Cargo registry sources").with["save-if"],
        "false",
        "the backstop restores caches and never saves conflicting keys",
      );
      assert.ok(
        !build.steps.some((s) => s.uses?.startsWith("actions/cache/save@")),
        "the backstop never saves workspace caches",
      );
      assert.equal(build.env.MERGE_QUEUE_FULL_WORKSPACE, "true");
      assert.equal(build.env.CARGO_BUILD_JOBS, "4");
      assert.equal(step(build, "Upload backstop Rust tests").with.overwrite, true);
      const queue = queueCi.jobs[queueShardsId];
      const full = backstop.jobs[shardsId];
      assert.equal(full.needs, buildId);
      assert.deepEqual(full.strategy.matrix, queue.strategy.matrix);
      assert.equal(full["timeout-minutes"], queue["timeout-minutes"]);
      assert.deepEqual(
        full.steps.map(({ uses }) => uses).filter(Boolean),
        queue.steps.map(({ uses }) => uses).filter(Boolean),
      );
      // A plain artifact action waits on a stalled transfer until the step times out.
      const upload = step(build, "Upload backstop Rust tests");
      const download = step(full, "Download backstop Rust tests");
      const queueDownload = step(queue, "Download merge-queue Rust tests");
      assert.equal(download.run, queueDownload.run);
      assert.equal(download["timeout-minutes"], queueDownload["timeout-minutes"]);
      assert.deepEqual(download.env, {
        GH_TOKEN: "${{ github.token }}",
        ARTIFACT_ID: `\${{ needs.${buildId}.outputs.artifact-id }}`,
        ARTIFACT_DIGEST: `\${{ needs.${buildId}.outputs.artifact-digest }}`,
      });
      assert.deepEqual(build.outputs, {
        "artifact-id": "${{ steps." + upload.id + ".outputs.artifact-id }}",
        "artifact-digest": "${{ steps." + upload.id + ".outputs.artifact-digest }}",
      });
      assert.deepEqual(full.permissions, { contents: "read", actions: "read" });
      const fullRun = step(full, "Run Rust tests");
      assert.match(
        fullRun.run,
        new RegExp(
          `rust-merge-queue-shards\\.mts shard target/merge-queue-bundle \\$\\{\\{ matrix\\.shard \\}\\} ${total}`,
        ),
      );
    }
    assert.deepEqual(backstop.permissions, { contents: "read" });
    assert.equal(backstop.concurrency["cancel-in-progress"], false);
  });

  test("a failed push backstop opens or updates a ci issue with the run linked", () => {
    const report = backstop.jobs["report-failure"];
    assert.deepEqual(report.needs, [
      "rust-tests-build",
      "rust-tests-build-integration",
      "rust-tests",
      "rust-tests-integration",
      "library-default-features",
    ]);
    assert.deepEqual(report.permissions, { issues: "write" });
    assert.match(report.if, /github\.event_name == 'push'/);
    assert.equal(report.env.COMMIT_URL.endsWith("/commit/${{ github.sha }}"), true);
    assert.match(report.if, /needs\.rust-tests-build\.result == 'failure'/);
    assert.match(report.if, /needs\.rust-tests-build-integration\.result == 'failure'/);
    assert.match(report.if, /needs\.rust-tests\.result == 'failure'/);
    assert.match(report.if, /needs\.rust-tests-integration\.result == 'failure'/);
    assert.match(report.if, /needs\.library-default-features\.result == 'failure'/);
    assert.equal(
      report.env.RUN_URL,
      "${{ github.server_url }}/${{ github.repository }}/actions/runs/${{ github.run_id }}",
    );
    const { run } = report.steps[0];
    assert.match(run, /gh issue create .*--label ci/);
    assert.match(run, /gh issue comment/);
    assert.equal(
      report.steps.some((candidate) => candidate.uses),
      false,
      "no checkout or third-party code",
    );
  });

  test("the backstop compiles the default-feature library tests in three shards", () => {
    const lane = backstop.jobs["library-default-features"];
    assert.equal(backstop.jobs["standalone-library"], undefined);
    assert.deepEqual(lane.strategy.matrix.shard, [1, 2, 3]);
    const test = step(lane, "Test the library with default features");
    assert.equal(
      test.env.RUSTC_WORKSPACE_WRAPPER,
      "${{ github.workspace }}/.github/scripts/standalone-shard-rustc.sh",
    );
    assert.match(test.run, /NM_TEST_SHARD=\$\(\(SHARD - 1\)\)/);
    assert.match(
      test.run,
      /cargo nextest run --locked -p no-mistakes-core --lib --no-fail-fast --retries 0/,
    );
    assert.doesNotMatch(test.run, /--all-features|--features|--workspace|--bins|--tests/);
    // The exit status must come from nextest, not from a pipe or process substitution that can race.
    assert.match(test.run, /\|\| status=\$\?/);
    assert.match(test.run, /time -v -o time\.log/);
    assert.doesNotMatch(test.run, />\(|\| tee/);
    assert.match(test.run, /env -u CARGO_BIN_EXE_no-mistakes/);
    assert.match(test.run, /target\/debug\/no-mistakes\b/);
    assert.match(test.run, /exit "\$status"/);
    assert.equal(lane.env.CARGO_BUILD_JOBS, "4");
    assert.equal(lane.env.CARGO_PROFILE_TEST_CODEGEN_UNITS, "4096");
    assert.equal(lane.env.CARGO_TARGET_DIR, undefined);
  });
}

test("AST-derived owners match every entry from the retired EXTRA_PATH_OWNERS and INSTA_SNAPSHOT_PATH_OWNERS lists", () => {
  const scopeSource = readFileSync(path.join(import.meta.dirname, "rust-crate-scope.mts"), "utf8");
  assert.doesNotMatch(scopeSource, /\bEXTRA_PATH_OWNERS\b/);
  assert.doesNotMatch(scopeSource, /\bINSTA_SNAPSHOT_PATH_OWNERS\b/);

  const retiredSnapshotOwners = [
    [
      "crates/no-mistakes-cli/tests/common/snapshots/postgres_positional_suffixes_direct.snap",
      ["no-mistakes-postgres-engine"],
    ],
    [
      "crates/no-mistakes-cli/tests/common/snapshots/postgres_positional_suffixes_parameterized.snap",
      ["no-mistakes-postgres-engine"],
    ],
  ];
  for (const [snapshotPath, expectedOwners] of retiredSnapshotOwners) {
    assert.deepEqual(snapshotOwnersForPath(snapshotPath, REPO_ROOT), expectedOwners, snapshotPath);
  }

  const retiredExtraOwners = [
    ...retiredSnapshotOwners,
    [".github/scripts/rust-markdown-inputs.txt", ["no-mistakes"]],
    [
      "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/diagnostics.md",
      ["no-mistakes", "no-mistakes-napi"],
    ],
    ["fixtures/postgres/erased-visit/walk.sql", ["no-mistakes-postgres-sql"]],
    ["fixtures/performance/postgres-annotations/src/entry-00.mts", ["no-mistakes-napi"]],
    ["fixtures/queries/legacy-target-symbols/commonjs.cts", ["no-mistakes-core"]],
    [
      "test-cases/docs/identifier-inventory/fixture/ignored.md",
      ["no-mistakes", "no-mistakes-core"],
    ],
    [
      "crates/no-mistakes-cli/tests/common/saved_fixture.rs",
      ["no-mistakes", "no-mistakes-invocation"],
    ],
    [
      "test-cases/rules/github-actions-action-input-policy/fixture/violations/.github/workflows/widgets.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-checkout-credentials/fixture/3304-uses/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-composite-step-schema/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-docker-host-ports/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-download-integrity/fixture/helpers/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-action-timeout-pair/fixture/fail-step/.github/workflows/ci.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-cache-key-policy/fixture/broad-hash/.github/workflows/cache.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-cache-setup-policy/fixture/workflows/.github/workflows/steps.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-env-policy/fixture/violations/.github/workflows/ci.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-job-permissions/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-job-timeouts/fixture/step-sum/.no-mistakes.yml",
      ["no-mistakes-core", "no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-local-action-checkout/fixture/unit/.no-mistakes.yml",
      ["no-mistakes-core", "no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-no-insta-snapshot-updates/fixture/demo/.github/workflows/check.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-no-poll-wait-job/fixture/report/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-no-required-pr-path-filters/fixture/.github/workflows/required.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-max-inline-script-lines/fixture/boundary/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-pinned-hash/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-actions-engine", "no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-pr-diff-range/fixture/report/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-script-expressions/fixture/pass/.no-mistakes.yml",
      ["no-mistakes-core", "no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-step-timeouts/fixture/missing/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-test-timeout-literals/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-vitest-project-selection/fixture/fail/.no-mistakes.yml",
      ["no-mistakes-rules-actions"],
    ],
    [
      "test-cases/rules/github-actions-workflow-script-paths/fixture/reported/.no-mistakes.yml",
      ["no-mistakes-core", "no-mistakes-rules-actions"],
    ],
    ["test-cases/rules/shell-compatibility/fixture/check.yml", ["no-mistakes-rules-actions"]],
    [
      "fixtures/shell-compatibility/bash-region-coverage/declare-global-array.sh",
      ["no-mistakes-rules-actions"],
    ],
    ["fixtures/lockfile/pnpm-parser/basic.yaml", ["no-mistakes-lockfile"]],
    ["fixtures/rules/pnpm12-issue-1035/case/pnpm-lock.yaml", ["no-mistakes-lockfile"]],
    ["fixtures/test-plan/pnpm-impact/pnpm-lock.yaml", ["no-mistakes-lockfile"]],
    ["fixtures/test-plan/swift-resolved/fixture/Package.resolved", ["no-mistakes-lockfile"]],
    ["test-cases/lockfile/npm/fixture/package-lock.json", ["no-mistakes-lockfile"]],
    ["test-cases/keyed-diff/basic/fixture/before.json", ["no-mistakes-lockfile"]],
    ["test-cases/eslint-snippets/fixture/executor-append-chain/fragments.ts", ["no-mistakes"]],
    ["fixtures/invocation/deadline-json/unicode.json", ["no-mistakes-invocation"]],
    ["fixtures/coverage/standard_records.lcov", ["no-mistakes-coverage"]],
    ["fixtures/metrics/complexity/example.ts", ["no-mistakes-metrics", "no-mistakes-rule-kernel"]],
    ["fixtures/metrics/crap/ceiling.rs", ["no-mistakes-rules-quality"]],
    [
      "fixtures/metrics/duplication/send.ts",
      ["no-mistakes-metrics", "no-mistakes-rules-quality", "no-mistakes-ts-facts"],
    ],
    [
      "test-cases/rules/complexity/fixture/rust-same-line-macros/src/two_macros.rs",
      ["no-mistakes-core", "no-mistakes-rules-quality", "no-mistakes"],
    ],
  ];

  const targetedCases = [];
  for (const [samplePath, expectedDirect] of retiredExtraOwners) {
    const expectedSelected = [...expandReverseDeps(expectedDirect, graph)].sort();
    targetedCases.push([samplePath, expectedSelected]);
    const selection = select([samplePath]);
    assert.equal(selection.all, false, samplePath);
    assert.deepEqual([...selection.selectedCrates].sort(), expectedSelected, samplePath);
  }

  const targeted = spawnSync(
    process.execPath,
    [
      "-e",
      `const assert = require("node:assert/strict");
       const { expandReverseDeps, getGraphForPaths, ownersForPath } = require("./rust-crate-scope.mts");
       const cases = ${JSON.stringify(targetedCases)};
       const targetedGraph = getGraphForPaths(${JSON.stringify(REPO_ROOT)}, cases.map(([samplePath]) => samplePath));
       for (const [samplePath, expected] of cases) {
         const owners = ownersForPath(samplePath, targetedGraph);
         assert.ok(owners, samplePath);
         assert.deepEqual([...expandReverseDeps(owners, targetedGraph)].sort(), expected, samplePath);
       }`,
    ],
    { cwd: import.meta.dirname, encoding: "utf8" },
  );
  assert.equal(targeted.status, 0, targeted.stderr);
});

test("moving a rule, fixture, include_str!, #[path], and cross-crate snapshot to another crate needs no rust-crate-scope edit", () => {
  const beforeRoot = path.join(import.meta.dirname, "fixtures/derived-owners/before");
  const afterRoot = path.join(import.meta.dirname, "fixtures/derived-owners/after");
  const beforeGraph = loadWorkspaceGraph(beforeRoot);
  const afterGraph = loadWorkspaceGraph(afterRoot);

  const ruleFixture = "test-cases/rules/sample-rule/fixture/case.yml";
  const includedFile = "fixtures/sample-data/item.txt";
  const sharedModule = "crates/crate-b/src/shared.rs";
  const unreferenced = "test-cases/rules/unreferenced-rule/fixture/case.yml";

  assert.deepEqual(ownersForPath(ruleFixture, beforeGraph), ["crate-a"]);
  assert.deepEqual(ownersForPath(includedFile, beforeGraph), ["crate-a"]);
  assert.deepEqual(ownersForPath(sharedModule, beforeGraph), ["crate-a", "crate-b"]);
  assert.deepEqual(ownersForPath("crates/crate-b/tests/snapshots/moved_snap.snap", beforeGraph), [
    "crate-a",
  ]);
  assert.deepEqual(
    snapshotOwnersForPath("crates/crate-b/tests/snapshots/moved_snap.snap", beforeRoot),
    ["crate-a"],
  );
  assert.equal(ownersForPath(unreferenced, beforeGraph), null);

  assert.deepEqual(ownersForPath(ruleFixture, afterGraph), ["crate-b"]);
  assert.deepEqual(ownersForPath(includedFile, afterGraph), ["crate-b"]);
  assert.deepEqual(ownersForPath(sharedModule, afterGraph), ["crate-b"]);
  assert.deepEqual(ownersForPath("crates/crate-a/tests/snapshots/moved_snap.snap", afterGraph), [
    "crate-b",
  ]);
  assert.deepEqual(
    snapshotOwnersForPath("crates/crate-a/tests/snapshots/moved_snap.snap", afterRoot),
    ["crate-b"],
  );
  assert.equal(ownersForPath(unreferenced, afterGraph), null);

  const unreferencedSelection = selectRustCrates([{ status: "M", path: unreferenced }], {
    triggersRust: () => true,
    graph: afterGraph,
  });
  assert.equal(unreferencedSelection.all, true);
  assert.deepEqual([...unreferencedSelection.selectedCrates].sort(), ["crate-a", "crate-b"]);
});

test("workspace member globs fail open even when triggersRust inspects derived owners", () => {
  const result = spawnSync(
    process.execPath,
    [
      "-e",
      `const path = require("node:path");
       const { extraOwnersForPath, formatScopeOutputs, selectRustCrates } = require("./rust-crate-scope.mts");
       const globRoot = path.join(process.cwd(), "fixtures/workspace-glob");
       const selection = selectRustCrates([{ path: "README.md" }], {
         triggersRust: (filePath) => extraOwnersForPath(filePath, globRoot).length > 0,
         repoRoot: globRoot,
       });
       process.stdout.write(formatScopeOutputs(selection));`,
    ],
    { cwd: import.meta.dirname, encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(`${result.stdout}native=true\n`, fullScope());
  assert.match(result.stderr, /Could not load the Cargo workspace graph; selecting all crates:/);
  assert.match(result.stderr, /glob member unsupported: crates\/\*/);
});

const siblingCoreFixture = "test-cases/rules/queue-rate-limit-error-delay/absent-edge-cases.ts";
const nestedCoverageFixture =
  "test-cases/rules/queue-rate-limit-error-delay/coverage/fixture/coverage.mjs";
const entryPath =
  "test-cases/codebase-analysis/value-flow-replacement-scale-16/fixture/src/entry.mts";
const docsFixturePath = "test-cases/docs/identifier-inventory/fixture/ignored.md";
// The CLI's crate-selection lines for each path. Each path gets its own targeted graph, as in the CLI,
// so one path's needles cannot hide another's miss. One child shares startup and the manifest read.
let targetedOutputs;
const targetedOutput = (filePath) => {
  if (!targetedOutputs) {
    const paths = [siblingCoreFixture, nestedCoverageFixture, entryPath, docsFixturePath];
    const result = spawnSync(
      process.execPath,
      [
        "-e",
        `const { formatScopeOutputs, getGraphForPaths, selectRustCrates } = require("./rust-crate-scope.mts");
         const { triggersRust } = require("./rust-pr-scope.mts");
         const paths = ${JSON.stringify(paths)};
         const scope = (path) => {
           const graph = getGraphForPaths(${JSON.stringify(REPO_ROOT)}, [path]);
           return formatScopeOutputs(selectRustCrates([{ path }], { triggersRust, graph }));
         };
         process.stdout.write(JSON.stringify(Object.fromEntries(paths.map((path) => [path, scope(path)]))));`,
      ],
      { cwd: import.meta.dirname, encoding: "utf8" },
    );
    assert.equal(result.status, 0, result.stderr);
    targetedOutputs = JSON.parse(result.stdout);
  }
  return targetedOutputs[filePath];
};

test("pruned shared containers still attribute child fixtures loaded via container-rooted helpers", () => {
  const workspaceResolve =
    "test-cases/codebase-analysis/workspace-resolve-check/fixture/packages/app/alias.mts";
  assert.deepEqual(ownersForPath(workspaceResolve, graph), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-napi",
  ]);
  const selection = select([workspaceResolve]);
  assert.equal(selection.all, false);
  assert.deepEqual([...selection.selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-napi",
    "no-mistakes-register-ops",
    "no-mistakes-register-postgres",
    "no-mistakes-register-quality",
    "no-mistakes-register-testing",
    "no-mistakes-rules-graph-policy",
    "no-mistakes-rules-web",
    "no-mistakes-test-plan",
  ]);
  assert.deepEqual(
    ownersForPath("fixtures/performance/postgres-annotations/src/entry-00.mts", graph),
    ["no-mistakes-napi"],
  );

  // Nested helper arguments stay scoped to the subdirectory instead of leaking to sibling fixtures.
  // The queues crate owns the rule ID, while core still reads absent-edge-cases.ts directly.
  assert.deepEqual(ownersForPath(siblingCoreFixture, graph), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-rules-queues",
  ]);
  assert.deepEqual([...select([siblingCoreFixture]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-napi",
    "no-mistakes-register-ops",
    "no-mistakes-register-postgres",
    "no-mistakes-register-quality",
    "no-mistakes-register-testing",
    "no-mistakes-rules-graph-policy",
    "no-mistakes-rules-queues",
    "no-mistakes-rules-web",
    "no-mistakes-test-plan",
  ]);
  assert.deepEqual(ownersForPath(nestedCoverageFixture, graph), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-rules-queues",
    "no-mistakes-ts-facts",
  ]);
  assert.ok(select([nestedCoverageFixture]).selectedCrates.has("no-mistakes-ts-facts"));

  // Targeted CLI scope matches the full-workspace graph for dynamic container fixtures.
  assert.match(targetedOutput(siblingCoreFixture), /^rust-ts-facts=false$/m);
  assert.match(targetedOutput(siblingCoreFixture), /^rust-queues-rules=true$/m);
  assert.match(targetedOutput(nestedCoverageFixture), /^rust-ts-facts=true$/m);
});

test("host-stub RULE_ID declarations and non-loader strings in core do not pull core for extracted rule fixtures", () => {
  const qualityFixture = "test-cases/rules/rust-max-lines-per-file/README.md";
  assert.deepEqual(ownersForPath(qualityFixture, graph), ["no-mistakes-rules-quality"]);
  assert.deepEqual([...select([qualityFixture]).selectedCrates].sort(), [
    "no-mistakes",
    "no-mistakes-napi",
    "no-mistakes-register-quality",
    "no-mistakes-rules-quality",
  ]);

  const duplicationFixture = "test-cases/rules/duplication/README.md";
  assert.ok(!ownersForPath(duplicationFixture, graph).includes("no-mistakes-core"));
  assert.ok(!select([duplicationFixture]).selectedCrates.has("no-mistakes-core"));

  const queueFixture = "test-cases/rules/queue-no-enqueue-in-transaction/configs/default.yml";
  assert.ok(!ownersForPath(queueFixture, graph).includes("no-mistakes-core"));
  assert.ok(ownersForPath(queueFixture, graph).includes("no-mistakes-rules-queues"));

  const tsconfigGateFixture = "test-cases/rules/tsconfig-gate-coverage/README.md";
  assert.deepEqual(ownersForPath(tsconfigGateFixture, graph), ["no-mistakes-rules-tsconfig-gate"]);
  assert.ok(!select([tsconfigGateFixture]).selectedCrates.has("no-mistakes-core"));

  // Core tests that genuinely read a rule fixture still match fixture-string and retain no-mistakes-core.
  const coreReadRuleFixture =
    "test-cases/rules/query-reached-per-item/plain-alternatives-fixture/.no-mistakes.yml";
  assert.ok(ownersForPath(coreReadRuleFixture, graph).includes("no-mistakes-core"));
  assert.ok(select([coreReadRuleFixture]).selectedCrates.has("no-mistakes-core"));
  assert.ok(ownersForPath(siblingCoreFixture, graph).includes("no-mistakes-core"));
});

test("deleting the sole fixture under a dynamic helper directory still selects its owning crate", () => {
  const deletedRoot = path.join(import.meta.dirname, "fixtures/deleted-dynamic-fixture");
  const deletedPath = "test-cases/rules/sample-rule/coverage/fixture/coverage.mjs";
  const siblingPath = "test-cases/rules/sample-rule/sibling.ts";
  const deletedLiteralPath = "fixtures/samples/alpha/input.txt";
  const sharedSnapshotPath = "crates/crate-other/tests/snapshots/shared_snap.snap";

  // Scope without a preloaded graph must still select crate-facts when coverage/ is absent.
  const deletedSelection = selectRustCrates([{ status: "D", path: deletedPath }], {
    triggersRust: () => true,
    repoRoot: deletedRoot,
  });
  assert.equal(deletedSelection.all, false);
  assert.deepEqual([...deletedSelection.selectedCrates].sort(), ["crate-core", "crate-facts"]);

  const siblingSelection = selectRustCrates([{ status: "M", path: siblingPath }], {
    triggersRust: () => true,
    repoRoot: deletedRoot,
  });
  assert.equal(siblingSelection.all, false);
  assert.deepEqual([...siblingSelection.selectedCrates].sort(), ["crate-core"]);

  // Deleting a literal fixture inside another crate's directory keeps both independent owners.
  const deletedGraph = loadWorkspaceGraph(deletedRoot);
  assert.deepEqual(ownersForPath(deletedLiteralPath, deletedGraph), ["crate-facts", "crate-other"]);
  const literalSelection = selectRustCrates([{ status: "D", path: deletedLiteralPath }], {
    triggersRust: () => true,
    graph: deletedGraph,
  });
  assert.equal(literalSelection.all, false);
  assert.deepEqual([...literalSelection.selectedCrates].sort(), [
    "crate-core",
    "crate-facts",
    "crate-other",
  ]);

  // Cross-crate snapshots combine writer and compile-time readers while keeping audit writer-only.
  assert.deepEqual(snapshotOwnersForPath(sharedSnapshotPath, deletedRoot), ["crate-core"]);
  assert.deepEqual(ownersForPath(sharedSnapshotPath, deletedGraph), ["crate-core", "crate-other"]);
});

test("lazy dynamic-container owner lookup failures and missing ast-grep in CI both fail open", (t) => {
  const result = spawnSync(
    process.execPath,
    [
      "-e",
      `const assert = require("node:assert/strict");
       const path = require("node:path");
       const { formatScopeOutputs, loadWorkspaceGraph, ownersForPath, selectRustCrates } = require("./rust-crate-scope.mts");
       const root = path.join(process.cwd(), "fixtures/deleted-dynamic-fixture");
       const loaded = loadWorkspaceGraph(root);
       const origPath = process.env.PATH;
       process.env.PATH = "";
       const selection = selectRustCrates([{ path: "test-cases/rules/sample-rule/sibling.ts" }], {
         triggersRust: () => true,
         graph: loaded,
       });
       assert.equal(loaded.pathOwners.dynamicResolved, false);
       process.env.PATH = origPath;
       assert.deepEqual(
         ownersForPath("test-cases/rules/sample-rule/coverage/fixture/coverage.mjs", loaded),
         ["crate-core", "crate-facts"],
       );
       assert.equal(loaded.pathOwners.dynamicResolved, true);
       process.stdout.write(formatScopeOutputs(selection));`,
    ],
    { cwd: import.meta.dirname, encoding: "utf8" },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(`${result.stdout}native=true\n`, fullScope());
  assert.match(result.stderr, /Could not load the Cargo workspace graph; selecting all crates:/);

  const installStep = workflow.jobs.changes.steps.find(({ name }) => name === "Install ast-grep");
  const rustPathsStep = workflow.jobs.changes.steps.find(({ id }) => id === "rust-paths");
  assert.equal(installStep["continue-on-error"], true);
  assert.ok(
    workflow.jobs.changes["timeout-minutes"] >
      installStep["timeout-minutes"] + rustPathsStep["timeout-minutes"],
    "changes job timeout must leave headroom beyond Install ast-grep and Check Rust paths",
  );

  const runnerTemp = mkdtempSync(path.join(tmpdir(), "missing-ast-grep-"));
  t.after(() => rmSync(runnerTemp, { recursive: true, force: true }));
  const output = path.join(runnerTemp, "github-output");
  const { run } = workflow.jobs.changes.steps.find(({ id }) => id === "rust-paths");
  const missingAstGrep = spawnSync("bash", ["-c", `command() { return 1; }\n${run}`], {
    cwd: REPO_ROOT,
    encoding: "utf8",
    env: {
      ...process.env,
      BASE_SHA: "a".repeat(40),
      HEAD_SHA: "b".repeat(40),
      GITHUB_EVENT_NAME: "pull_request",
      GITHUB_REF_NAME: "feature",
      GITHUB_OUTPUT: output,
    },
  });
  assert.equal(missingAstGrep.status, 0, missingAstGrep.stderr);
  assert.equal(readFileSync(output, "utf8"), fullScope());
  assert.match(missingAstGrep.stderr, /ast-grep is unavailable; selecting all Rust crates\./);
});

test("bare-root candidate prefilter failure widens the follow-up scan", (t) => {
  const temp = mkdtempSync(path.join(tmpdir(), "bare-root-grep-error-"));
  t.after(() => rmSync(temp, { recursive: true, force: true }));
  const bin = path.join(temp, "bin");
  const log = path.join(temp, "invocations.log");
  mkdirSync(bin);
  const stripWrapperPath = [
    'self=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)',
    "case $PATH in",
    '  "$self:"*) PATH=${PATH#"$self:"}; export PATH ;;',
    "esac",
  ].join("\n");
  writeFileSync(
    path.join(bin, "git"),
    `#!/bin/sh
prev=""
for arg in "$@"; do
  if [ "$prev" = "-e" ] && [ "$arg" = "codebase-analysis" ]; then
    printf 'grep-error\\n' >> "$GIT_SCOPE_TEST_LOG"
    exit 2
  fi
  prev="$arg"
done
${stripWrapperPath}
exec git "$@"
`,
    { mode: 0o755 },
  );
  writeFileSync(
    path.join(bin, "ast-grep"),
    `#!/bin/sh
printf '%s\\n' '--scan-start-7f3c2d--' >> "$GIT_SCOPE_TEST_LOG"
for arg in "$@"; do
  printf 'arg=%s\\n' "$arg" >> "$GIT_SCOPE_TEST_LOG"
done
printf '%s\\n' '--scan-end-7f3c2d--' >> "$GIT_SCOPE_TEST_LOG"
${stripWrapperPath}
exec ast-grep "$@"
`,
    { mode: 0o755 },
  );

  const bareRoot = path.join(import.meta.dirname, "fixtures/bare-root-fixture");
  const result = spawnSync(
    process.execPath,
    [
      "-e",
      `const { selectRustCrates } = require("./rust-crate-scope.mts");
       const { triggersRust } = require("./rust-pr-scope.mts");
       const selection = selectRustCrates(
         [{ status: "M", path: "test-cases/codebase-analysis/cross-file-fixture/src/cross-file.mts" }],
         { triggersRust, repoRoot: process.env.BARE_ROOT },
       );
       if (selection.all) throw new Error("expected scoped crate selection");`,
    ],
    {
      cwd: import.meta.dirname,
      encoding: "utf8",
      env: {
        ...process.env,
        PATH: `${bin}${path.delimiter}${process.env.PATH}`,
        BARE_ROOT: bareRoot,
        GIT_SCOPE_TEST_LOG: log,
      },
    },
  );
  assert.equal(result.status, 0, result.stderr);
  const logged = readFileSync(log, "utf8");
  assert.match(logged, /^grep-error$/m);
  const scans = logged.split("--scan-end-7f3c2d--\n").slice(0, -1);
  assert.equal(scans.length, 2);
  assert.match(scans[1], /^arg=crates\/crate-facts$/m);
});

test("bare fixtures/test-cases root joins with relative literals still select their reader crate", () => {
  assert.deepEqual(ownersForPath(entryPath, graph), ["no-mistakes-core", "no-mistakes-ts-facts"]);
  assert.ok(select([entryPath]).selectedCrates.has("no-mistakes-ts-facts"));
  assert.match(targetedOutput(entryPath), /^rust-ts-facts=true$/m);

  const foreignEntryPath =
    "test-cases/codebase-analysis/value-flow-foreign-parameter-timing/fixture/src/entry.mts";
  assert.deepEqual(ownersForPath(foreignEntryPath, graph), [
    "no-mistakes-core",
    "no-mistakes-ts-facts",
  ]);

  const sqlLocationPath = "fixtures/postgres-facts/source/unicode-locations.sql";
  assert.deepEqual(ownersForPath(sqlLocationPath, graph), [
    "no-mistakes",
    "no-mistakes-core",
    "no-mistakes-postgres-engine",
    "no-mistakes-postgres-sql",
    "no-mistakes-register-postgres",
  ]);
  assert.equal(select([sqlLocationPath]).jobs["rust-postgres"], true);

  assert.match(targetedOutput(docsFixturePath), /^rust-napi=true$/m);
  assert.match(targetedOutput(docsFixturePath), /^rust-postgres=false$/m);

  const bareRoot = path.join(import.meta.dirname, "fixtures/bare-root-fixture");
  const bareGraph = loadWorkspaceGraph(bareRoot);
  const splitEntry = "test-cases/codebase-analysis/scale-16/fixture/src/entry.mts";
  const splitSibling = "test-cases/codebase-analysis/scale-16/fixture/src/sibling.mts";
  const splitDeleted = "test-cases/codebase-analysis/scale-16/fixture/src/deleted.mts";
  const splitCrossFile = "test-cases/codebase-analysis/cross-file-fixture/src/cross-file.mts";

  assert.deepEqual(ownersForPath(splitEntry, bareGraph), ["crate-core", "crate-facts"]);
  assert.deepEqual(ownersForPath(splitSibling, bareGraph), ["crate-core"]);
  assert.deepEqual(ownersForPath(splitDeleted, bareGraph), ["crate-core", "crate-facts"]);
  assert.deepEqual(ownersForPath(splitCrossFile, bareGraph), ["crate-facts", "crate-unrelated"]);

  const targetedCrossFile = spawnSync(
    process.execPath,
    [
      "-e",
      `const assert = require("node:assert/strict");
       const { getGraphForPaths, ownersForPath } = require("./rust-crate-scope.mts");
       const graph = getGraphForPaths(${JSON.stringify(bareRoot)}, [${JSON.stringify(splitCrossFile)}]);
       assert.deepEqual(ownersForPath(${JSON.stringify(splitCrossFile)}, graph), ["crate-facts", "crate-unrelated"]);`,
    ],
    { cwd: import.meta.dirname, encoding: "utf8" },
  );
  assert.equal(targetedCrossFile.status, 0, targetedCrossFile.stderr);

  for (const [status, filePath, expectedCrates] of [
    ["M", splitEntry, ["crate-core", "crate-facts"]],
    ["M", splitSibling, ["crate-core"]],
    ["D", splitDeleted, ["crate-core", "crate-facts"]],
    ["M", splitCrossFile, ["crate-core", "crate-facts", "crate-unrelated"]],
    ["M", "fixtures/samples/sql/query.sql", ["crate-core", "crate-facts"]],
    ["M", "fixtures/samples/pair/case.sql", ["crate-core", "crate-facts"]],
    ["M", "fixtures/samples/chained/case.sql", ["crate-core", "crate-facts"]],
  ]) {
    const selection = selectRustCrates([{ status, path: filePath }], {
      triggersRust: () => true,
      repoRoot: bareRoot,
    });
    assert.equal(selection.all, false, filePath);
    assert.deepEqual([...selection.selectedCrates].sort(), expectedCrates, filePath);
  }
});
