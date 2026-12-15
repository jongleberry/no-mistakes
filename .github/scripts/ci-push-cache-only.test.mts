import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { family, plan } from "./cache-retention.mts";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import YAML from "yaml";
const ci = YAML.parse(
  readFileSync(path.resolve(import.meta.dirname, "../workflows/ci.yml"), "utf8"),
);

// docs/development/ci-builds.md: a push to main builds and saves caches, nothing else.
// Pushes to ci/cold-build and ci/warm-build-* measure the full suite and keep running it.
const MAIN_PUSH = "github.event_name == 'push' && github.ref == 'refs/heads/main'";

const PUSH_JOBS = [
  "ast-analysis",
  "changes",
  "docs-tests",
  "linux-runtime",
  "native-api-tests",
  "native-api-tests-macos",
  "native-rust-tests-macos",
  "native-test-build",
  "packages",
  "quality-rust",
  "quality-source",
  "retain-caches",
  "retain-caches-linux",
  "rust-coverage-build",
  "rust-tests-merge-group-build",
];

const NATIVE_API_STEPS = [
  "Exclude workspace from Microsoft Defender",
  "Checkout",
  "Validate build artifact source",
  "Set up pnpm and Node.js (attempt 1 of 2)",
  "Back off before Node.js setup attempt 2 of 2",
  "Retry pnpm and Node.js setup",
  "Install Rust",
  "Cache Cargo registry sources",
  "Cache native workspace artifacts by source",
  "Discard incomplete native cache restore",
  "Build native CLI and N-API addon",
  "Save verified workspace artifacts",
  "Upload native-runtime",
  "Upload native build diagnostics",
  "Download native-runtime",
  "Install pnpm dependencies",
  "Upload real N-API test durations",
];

// Every step that may run on a push to main, per job. Anything else must be skipped.
const ALLOWED_STEPS = {
  changes: [
    "Checkout",
    "Resolve diff base",
    "Check timeout-policy browser paths",
    "Check docs-only paths",
    "Install ast-grep",
    "Check Rust paths",
  ],
  "quality-source": [
    "Checkout",
    "Set up pnpm and Node.js (attempt 1 of 2)",
    "Back off before Node.js setup attempt 2 of 2",
    "Retry pnpm and Node.js setup",
    "Install pnpm dependencies",
    "Read Python version for frontend memory accounting",
    "Restore frontend memory accounting wheels",
    "Test frontend memory accounting",
    "Save frontend memory accounting wheels",
  ],
  "quality-rust": [
    "Checkout",
    "Install Rust",
    "Cache Rust quality artifacts",
    "Run isolated Rust quality check",
    "Diagnose Rust disk usage after failure",
  ],
  packages: [
    "Checkout",
    "Set up pnpm and Node.js (attempt 1 of 2)",
    "Back off before Node.js setup attempt 2 of 2",
    "Retry pnpm and Node.js setup",
    "Install Rust",
    "Cache Rust build artifacts",
    "Install pnpm dependencies",
    "Check Cargo packages",
    "Check npm packages",
    "Diagnose Rust disk usage after failure",
  ],
  "linux-runtime": [
    "Checkout",
    "Validate build artifact source",
    "Install Rust",
    "Cache Linux runtime artifacts",
    "Cache Linux workspace artifacts by source",
    "Discard incomplete Linux workspace cache restore",
    "Restore verified Linux compiler input timestamps",
    "Build Linux CLI",
    "Build Linux N-API addon",
    "Record verified Linux compiler inputs",
    "Save verified workspace artifacts",
    "Upload Linux runtime",
  ],
  "native-test-build": [
    "Exclude workspace from Microsoft Defender",
    "Checkout",
    "Validate build artifact source",
    "Install Rust",
    "Cache Cargo dependencies",
    "Precompile native Rust test targets",
    "Upload native-rust-archive",
    "Upload native-test-build-diagnostics",
  ],
  "native-rust-tests-macos": [
    "Checkout",
    "Validate build artifact source",
    "Install Rust",
    "Cache Cargo dependencies",
    "Precompile native Rust test targets",
    "Upload native-rust-archive",
    "Upload native-test-build-diagnostics",
    "Download native-rust-archive",
  ],
  "native-api-tests": NATIVE_API_STEPS,
  "native-api-tests-macos": NATIVE_API_STEPS.filter((name) => !name.startsWith("Exclude")),
  "rust-coverage-build": [
    "Checkout",
    "Validate build artifact source",
    "Install Rust",
    "Cache Cargo registry sources",
    "Cache coverage workspace artifacts by source",
    "Restore verified coverage compiler input timestamps",
    "Discard unusable coverage cache restore",
    "Install Rust coverage tools",
    "Identify restored coverage input manifest",
    "Restore instrumented library test executable",
    "Build and archive instrumented Rust tests",
    "Stage instrumented library test executable",
    "Trim coverage cache after archiving tests",
    "Save verified workspace artifacts",
    "Save instrumented library test executable",
    "Upload instrumented Rust tests",
    "Diagnose Rust disk usage after failure",
  ],
  "rust-tests-merge-group-build": [
    "Checkout",
    "Install Rust",
    "Cache Cargo registry sources",
    "Cache merge-queue workspace artifacts by source",
    "Restore verified merge-queue compiler input timestamps",
    "Discard unusable merge-queue cache restore",
    "Install nextest",
    "Build and archive merge-queue Rust tests",
    "Record verified merge-queue compiler inputs",
    "Trim merge-queue cache after building",
    "Save verified workspace artifacts",
    "Diagnose Rust disk usage after failure",
  ],
  "docs-tests": [
    "Checkout",
    "Install Rust",
    "Cache Rust doctest artifacts",
    "Build Rust doctest dependencies without running doctests",
    "Diagnose Rust disk usage after failure",
  ],
  "ast-analysis": [
    "Checkout",
    "Restore ast-grep release zip",
    "Install ast-grep",
    "Save ast-grep release zip",
  ],
  "retain-caches": [],
  "retain-caches-linux": [],
};

const expr = (value) =>
  String(value ?? "")
    .replace(/^\s*\$\{\{\s*|\s*\}\}\s*$/g, "")
    .replace(/\s+/g, " ")
    .trim();
const statusFunction = (value) => /\b(always|cancelled|failure|success)\(\)/.test(expr(value));
// Only forms that exclude a push to main outright; anything else is treated as able to run.
const excludesMainPush = (value) => {
  const text = expr(value);
  return [
    new RegExp(`(^|&& )!\\(${escape(MAIN_PUSH)}\\)( &&|$)`),
    /(^|&& )github\.event_name == 'pull_request'( &&|$)/,
    /(^|&& )github\.event_name == 'merge_group'( &&|$)/,
    /^github\.event_name == 'workflow_dispatch' &&/,
    /\(github\.event_name == 'pull_request' \|\| github\.event_name == 'merge_group'\)/,
  ].some((pattern) => pattern.test(text));
};
function escape(text) {
  return text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

const memo = new Map();
function jobRuns(id) {
  if (memo.has(id)) return memo.get(id);
  const job = ci.jobs[id];
  const needs = [job.needs ?? []].flat();
  const runs =
    !excludesMainPush(job.if) && (statusFunction(job.if) || needs.every((need) => jobRuns(need)));
  memo.set(id, runs);
  return runs;
}

function stepRuns(job, step) {
  if (excludesMainPush(step.if)) return false;
  const text = expr(step.if);
  for (const [, id] of text.matchAll(
    /steps\.([\w-]+)\.outcome (?:== 'success'|== 'failure'|!= 'skipped')/g,
  )) {
    const upstream = job.steps.find((candidate) => candidate.id === id);
    if (upstream && !stepRuns(job, upstream)) return false;
  }
  return true;
}

const runningJobs = () => Object.keys(ci.jobs).filter(jobRuns);
const runningSteps = (id) =>
  (ci.jobs[id].steps ?? []).filter((step) => stepRuns(ci.jobs[id], step));

test("only the cache-building jobs can run on a push to main", () => {
  assert.deepEqual(runningJobs().sort(), PUSH_JOBS);
});

test("measurement-branch pushes keep running everything", () => {
  assert.deepEqual(ci.on.push.branches, ["main", "ci/cold-build", "ci/warm-build-*"]);
  for (const [id, job] of Object.entries(ci.jobs)) {
    const text = expr(job.if);
    assert.ok(!/event_name != 'push'/.test(text), `${id} must test the main ref, not every push`);
    if (!id.startsWith("retain-caches") && text.includes(MAIN_PUSH))
      assert.ok(text.includes(`!(${MAIN_PUSH})`), id);
  }
});

test("the steps that run on a push to main are exactly the allowlist", () => {
  for (const id of PUSH_JOBS) {
    const allowed = ALLOWED_STEPS[id];
    assert.deepEqual(
      runningSteps(id)
        .map((step) => step.name)
        .sort(),
      [...allowed].sort(),
      id,
    );
  }
});

test("quality-rust skips the test and lint-only entries on a push to main", () => {
  const run = ci.jobs["quality-rust"].steps.find(
    ({ name }) => name === "Run isolated Rust quality check",
  );
  for (const name of ["PostgreSQL source identities", "default-feature Clippy"])
    assert.ok(run.if.includes(`matrix.name != '${name}'`), name);
  const names = ci.jobs["quality-rust"].strategy.matrix.include.map(({ name }) => name);
  for (const name of ["PostgreSQL source identities", "default-feature Clippy"])
    assert.ok(names.includes(name));
  const cache = ci.jobs["quality-rust"].steps.find(
    ({ name }) => name === "Cache Rust quality artifacts",
  );
  assert.equal(cache.if, "${{ env.COLD_BUILD != 'true' }}");
  assert.ok(cache.with["save-if"].includes("matrix.name != 'default-feature Clippy'"));
  assert.ok(cache.with["save-if"].includes("matrix.name != 'PostgreSQL source identities'"));
});

test("the release warnings lane lints release-only Rust code", () => {
  const quality = ci.jobs["quality-rust"];
  const release = quality.strategy.matrix.include.find(({ name }) => name === "release warnings");
  assert.ok(release, "release warnings lane");
  assert.match(release.command, /^cargo clippy /);
  assert.ok(release.command.split(" ").includes("--release"));
  const rust = quality.steps.find(({ name }) => name === "Install Rust");
  const components = rust.with.components.match(
    /^\$\{\{\s*startsWith\(matrix\.command,\s*'cargo clippy '\)\s*&&\s*'([^']*)'\s*\|\|\s*''\s*\}\}$/,
  );
  assert.ok(components, "component list for Clippy commands");
  const selected = components[1].split(",").map((name) => name.trim());
  assert.ok(selected.includes("clippy"), "Clippy toolchain component");
});

test("the frontend wheel install runs on a push to main but its tests do not", () => {
  const step = ci.jobs["quality-source"].steps.find(
    ({ name }) => name === "Test frontend memory accounting",
  );
  const guard = 'if [[ "$GITHUB_EVENT_NAME" != push || "$GITHUB_REF" != refs/heads/main ]]; then';
  assert.equal(step.run.split(guard).length - 1, 1);
  const unguarded = step.run.replace(new RegExp(`${escape(guard)}[\\s\\S]*?\\n\\s*fi\\n`, "g"), "");
  assert.match(unguarded, /install-wheels\.sh/);
  assert.doesNotMatch(unguarded, /node --test|test_accounting|python/);
});

test("every cache save stays reachable on a push to main", () => {
  const saves = [];
  const keys = new Set();
  for (const [id, job] of Object.entries(ci.jobs)) {
    for (const step of job.steps ?? []) {
      if (step.uses?.startsWith("actions/cache/save@")) {
        saves.push(`${id}/${step.name}`);
        assert.ok(jobRuns(id), `${id} holds ${step.name} but cannot run on push`);
        assert.ok(stepRuns(job, step), `${id}/${step.name} cannot run on push`);
      }
      if (step.uses?.startsWith("Swatinem/rust-cache@") && jobRuns(id) && stepRuns(job, step))
        keys.add(step.with["shared-key"]);
    }
  }
  assert.ok(saves.length >= 7, `expected the workspace cache saves, found ${saves.length}`);
  // A rust-cache that saves on main must run on a push, or share its key with one that does.
  for (const [id, job] of Object.entries(ci.jobs)) {
    for (const step of job.steps ?? []) {
      if (!step.uses?.startsWith("Swatinem/rust-cache@")) continue;
      if (!/github\.ref == 'refs\/heads\/main'/.test(step.with["save-if"] ?? "")) continue;
      const runs = jobRuns(id) && stepRuns(job, step);
      assert.ok(
        runs || keys.has(step.with["shared-key"]),
        `${id}/${step.name} saves ${step.with["shared-key"]} on main but nothing refreshes it on push`,
      );
    }
  }
  assert.ok(jobRuns("retain-caches"));
  assert.match(ci.jobs["retain-caches"].if, /github\.event_name == 'push'/);
});

test("aggregate gates skip on a push to main and keep their required-check names", () => {
  assert.equal(ci.jobs.quality.name, "Lint and source checks");
  assert.equal(ci.jobs["tests-gate"].name, "Tests with coverage");
  for (const id of ["quality", "tests-gate"]) assert.ok(excludesMainPush(ci.jobs[id].if), id);
  assert.ok(!jobRuns("quality") && !jobRuns("tests-gate"));
});

test("Cargo package verification compiles packaged sources without debug symbols", () => {
  const verify = ci.jobs.packages.steps.find(({ name }) => name === "Check Cargo packages");
  assert.equal(verify.run, "cargo publish --dry-run --locked --workspace");
  assert.equal(verify.env.CARGO_PROFILE_DEV_DEBUG, "0");
});

test("merge groups and pull requests are not matched by the push guard", () => {
  const guard = `!(${MAIN_PUSH})`;
  // The guard is false only for a push to main, so other events evaluate the rest of the condition.
  for (const [id, job] of Object.entries(ci.jobs)) {
    const text = expr(job.if);
    if (!text.includes(guard)) continue;
    assert.ok(!jobRuns(id), id);
    assert.ok(!text.replace(guard, "").includes("event_name == 'push'"), id);
  }
});

test("push and merge group triggers are unchanged", () => {
  assert.deepEqual(ci.on.merge_group, { types: ["checks_requested"] });
  assert.deepEqual(ci.on.push.branches, ["main", "ci/cold-build", "ci/warm-build-*"]);
});

test("merge_group runs no coverage and packages while running uninstrumented Rust tests and AST analysis", () => {
  assert.match(expr(ci.jobs.packages.if), /github\.event_name != 'merge_group'/);
  for (const id of ["rust-coverage-build", "rust-coverage-shards", "tests"]) {
    assert.doesNotMatch(expr(ci.jobs[id].if), /merge_group/, id);
    assert.match(expr(ci.jobs[id].if), /pull_request|refs\/heads\/main/, id);
  }
  assert.match(expr(ci.jobs["javascript-coverage"].if), /github\.event_name == 'pull_request'/);
  assert.match(expr(ci.jobs["crate-tests"].if), /github\.event_name != 'merge_group'/);
  const actionsRulesStep = ci.jobs["crate-tests"].steps.find(({ id }) => id === "actions-rules");
  assert.match(expr(actionsRulesStep.if), /github\.event_name != 'merge_group'/);
  assert.match(expr(ci.jobs.tests.if), /github\.event_name == 'pull_request'/);
  assert.doesNotMatch(expr(ci.jobs.tests.if), /merge_group/);
  assert.equal(
    expr(ci.jobs["rust-tests-merge-group"].if),
    "github.event_name != 'pull_request' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.rust == 'true'",
  );
  assert.match(expr(ci.jobs["ast-analysis"].if), /needs\.linux-runtime\.result == 'success'/);
  assert.doesNotMatch(expr(ci.jobs["ast-analysis"].if), /merge_group/);
  assert.match(expr(ci.jobs["tests-gate"].if), /!cancelled\(\)/);
  assert.doesNotMatch(expr(ci.jobs["tests-gate"].if), /merge_group/);
  assert.equal(
    expr(ci.jobs["tests-gate"].steps.at(-1).env.PATCH_REQUIRED),
    "github.event_name == 'pull_request'",
  );
});

test("consumer-check shares one non-cancelling concurrency group on push to main and isolates dispatch", () => {
  const consumer = YAML.parse(
    readFileSync(path.resolve(import.meta.dirname, "../workflows/consumer-check.yml"), "utf8"),
  );
  assert.equal(consumer.concurrency["cancel-in-progress"], false);
  assert.equal(
    consumer.concurrency.group,
    "${{ github.workflow }}-${{ github.event_name == 'workflow_dispatch' && format('dispatch-{0}', inputs.source_ref || github.run_id) || github.ref }}",
  );
  assert.deepEqual(consumer.on.push.branches, ["main"]);
});

test("consumer-check keeps thin-LTO profile parity across rust-cache, workspace cache, build, and retention", () => {
  const consumer = YAML.parse(
    readFileSync(path.resolve(import.meta.dirname, "../workflows/consumer-check.yml"), "utf8"),
  );
  const build = consumer.jobs.build;
  assert.deepEqual(build.env, {
    CARGO_PROFILE_CONSUMER_CHECK_INHERITS: "release",
    CARGO_PROFILE_CONSUMER_CHECK_LTO: "thin",
    CARGO_PROFILE_CONSUMER_CHECK_CODEGEN_UNITS: "16",
  });
  const rustCache = build.steps.find((step) => step.uses?.startsWith("Swatinem/rust-cache@"));
  const restore = build.steps.find((step) => step.uses?.startsWith("actions/cache/restore@"));
  const save = build.steps.find((step) => step.uses?.startsWith("actions/cache/save@"));
  const buildCli = build.steps.find((step) => step.name === "Build CLI");
  const restoreInputs = build.steps.find(
    (step) => step.name === "Restore verified consumer-check compiler input timestamps",
  );
  const captureInputs = build.steps.find((step) =>
    step.run?.includes("cargo-cache-inputs.mts capture"),
  );
  assert.ok(rustCache && restore && save && buildCli && restoreInputs && captureInputs);
  assert.equal(buildCli.env, undefined, "profile env must live on jobs.build.env, not Build CLI");
  assert.match(buildCli.run, /--profile consumer-check/);
  assert.equal(rustCache.with["shared-key"], "consumer-check-v1");
  assert.equal(rustCache.with["cache-workspace-crates"], false);
  assert.equal(rustCache.with["save-if"], `\${{ ${MAIN_PUSH} }}`);
  assert.equal(
    restore.uses.match(/^actions\/cache\/restore@([a-f0-9]{40})$/)[1],
    save.uses.match(/^actions\/cache\/save@([a-f0-9]{40})$/)[1],
  );
  assert.equal(
    restore.if?.includes("github.event_name"),
    false,
    "manual dispatches may also restore workspace cache",
  );
  for (const token of [
    "consumer-check-workspace-v1-",
    "steps.rust-toolchain.outputs.cachekey",
    "env.RUSTFLAGS",
    "env.CARGO_PROFILE_CONSUMER_CHECK_INHERITS",
    "env.CARGO_PROFILE_CONSUMER_CHECK_LTO",
    "env.CARGO_PROFILE_CONSUMER_CHECK_CODEGEN_UNITS",
    "hashFiles('crates/**/*.rs', 'crates/*/src/**/*.sql', 'crates/*/src/**/*.txt', 'crates/*/src/**/*.inc')",
  ]) {
    assert.ok(restore.with.key.includes(token), token);
  }
  const restoreKeys = restore.with["restore-keys"]
    .trim()
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
  assert.equal(
    restoreKeys.length,
    1,
    "consumer-check workspace fallback must require matching Cargo manifests and lockfile",
  );
  assert.ok(
    restoreKeys[0].includes(
      "hashFiles('Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml', 'crates/**/Cargo.toml')",
    ),
  );
  assert.equal(restore.with.path, save.with.path);
  for (const expectedPath of [
    "target/consumer-check",
    "target/.rustc_info.json",
    "${{ runner.temp }}/consumer-check-cargo-inputs",
  ]) {
    assert.ok(restore.with.path.includes(expectedPath), expectedPath);
  }
  assert.ok(build.steps.indexOf(rustCache) < build.steps.indexOf(restore));
  assert.ok(build.steps.indexOf(restore) < build.steps.indexOf(restoreInputs));
  assert.ok(build.steps.indexOf(restoreInputs) < build.steps.indexOf(buildCli));
  assert.ok(build.steps.indexOf(buildCli) < build.steps.indexOf(captureInputs));
  assert.ok(build.steps.indexOf(captureInputs) < build.steps.indexOf(save));
  assert.match(restoreInputs.run, /-f \.github\/scripts\/cargo-cache-inputs\.mts/);
  assert.match(
    restoreInputs.run,
    /rm -rf target\/consumer-check target\/\.rustc_info\.json "\$RUNNER_TEMP\/consumer-check-cargo-inputs"/,
  );
  assert.equal(captureInputs["continue-on-error"], true);
  assert.ok(captureInputs.if.includes(MAIN_PUSH));
  assert.ok(captureInputs.if.includes(`steps.${restore.id}.outputs.cache-hit != 'true'`));
  assert.ok(save.if.includes(MAIN_PUSH));
  assert.ok(save.if.includes(`steps.${restore.id}.outputs.cache-hit != 'true'`));
  assert.ok(save.if.includes(`steps.${captureInputs.id}.outcome == 'success'`));
  assert.equal(save["continue-on-error"], true);
  assert.equal(save.with.key, `\${{ steps.${restore.id}.outputs.cache-primary-key }}`);

  const depKey = "v0-rust-consumer-check-v1-Linux-x64-abcdef01-4b0261ab";
  const wsKey =
    "consumer-check-workspace-v1-2026112520dd--D warnings-release-thin-16-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
  assert.deepEqual(family(depKey), {
    name: "dependencies:consumer-check-v1:Linux-x64:abcdef01",
    preferred: 1,
  });
  assert.deepEqual(family(wsKey), {
    name: "consumer-check-workspace-v1",
    preferred: 1,
  });
  assert.deepEqual(
    plan(
      [
        {
          id: 1,
          key: depKey,
          ref: "refs/heads/main",
          size_in_bytes: 100,
          created_at: "2026-12-06T00:00:00Z",
          last_accessed_at: "2026-12-06T00:00:00Z",
        },
        {
          id: 2,
          key: wsKey,
          ref: "refs/heads/main",
          size_in_bytes: 100,
          created_at: "2026-12-06T00:00:00Z",
          last_accessed_at: "2026-12-06T00:00:00Z",
        },
      ],
      {},
    ).remove,
    [],
  );
});

test("tests-gate accepts merge_group skips and requires uninstrumented Rust and JS shards", () => {
  const script = path.resolve(import.meta.dirname, "tests-gate.mts");
  const run = (results, env = {}) =>
    spawnSync(process.execPath, [script], {
      encoding: "utf8",
      env: {
        ...process.env,
        PATCH_REQUIRED: "false",
        RUST_REQUIRED: "true",
        MACOS_REQUIRED: "true",
        WINDOWS_REQUIRED: "true",
        MACOS_EVENT: "merge_group",
        RESULTS: JSON.stringify(results),
        ...env,
      },
    });
  const base = {
    packages: { result: "skipped" },
    "javascript-shards": { result: "success" },
    "javascript-coverage": { result: "skipped" },
    tests: { result: "skipped" },
    "rust-tests-merge-group": { result: "success" },
  };
  assert.equal(run(base).status, 0);
  assert.equal(run({ ...base, "rust-tests-merge-group": { result: "skipped" } }).status, 1);
  assert.equal(
    run({ ...base, "rust-tests-merge-group": { result: "skipped" } }, { RUST_REQUIRED: "false" })
      .status,
    0,
  );
  assert.equal(run({ ...base, "javascript-shards": { result: "skipped" } }).status, 1);
  assert.equal(run({ ...base, "javascript-shards": { result: "failure" } }).status, 1);
  assert.equal(run({ ...base, packages: { result: "failure" } }).status, 1);
  const pr = {
    ...base,
    packages: { result: "success" },
    tests: { result: "success" },
    "rust-tests-merge-group": { result: "skipped" },
    "javascript-coverage": { result: "success" },
  };
  const prEnv = { PATCH_REQUIRED: "true", MACOS_EVENT: "pull_request" };
  assert.equal(run(pr, prEnv).status, 0);
  assert.equal(run({ ...pr, "javascript-coverage": { result: "skipped" } }, prEnv).status, 1);
  assert.equal(run({ ...pr, "javascript-coverage": { result: "failure" } }, prEnv).status, 1);
  assert.equal(
    run(
      {
        ...base,
        packages: { result: "success" },
        tests: { result: "skipped" },
        "rust-tests-merge-group": { result: "success" },
      },
      {
        MACOS_EVENT: "workflow_dispatch",
      },
    ).status,
    0,
  );
  const crateFalse = {
    LOCKFILE_REQUIRED: "false",
    INVOCATION_REQUIRED: "false",
    COMPLEXITY_REQUIRED: "false",
    COVERAGE_REQUIRED: "false",
    POSTGRES_REQUIRED: "false",
    QUEUES_RULES_REQUIRED: "false",
    IMPACTED_CHECKS_REQUIRED: "false",
    TSCONFIG_GATE_REQUIRED: "false",
    WORKFLOW_TOPOLOGY_REQUIRED: "false",
    RULE_KERNEL_REQUIRED: "false",
    TS_FACTS_REQUIRED: "false",
  };
  const crate = { ...base, "crate-tests": { result: "skipped" } };
  assert.equal(run(crate, { ...crateFalse, ACTIONS_RULES_REQUIRED: "true" }).status, 0);
  assert.equal(
    run(crate, { ...crateFalse, ACTIONS_RULES_REQUIRED: "true", LOCKFILE_REQUIRED: "true" }).status,
    1,
  );
  const dispatch = {
    ...base,
    packages: { result: "success" },
    tests: { result: "skipped" },
    "javascript-coverage": { result: "success" },
    "rust-tests-merge-group": { result: "success" },
    "crate-tests": { result: "success" },
  };
  const env = {
    ...crateFalse,
    ACTIONS_RULES_REQUIRED: "true",
    MACOS_EVENT: "workflow_dispatch",
    PATCH_REQUIRED: "false",
  };
  assert.equal(run(dispatch, env).status, 0);
  assert.equal(run({ ...dispatch, "crate-tests": { result: "skipped" } }, env).status, 1);
  assert.equal(
    run(
      { ...pr, "crate-tests": { result: "skipped" } },
      { ...prEnv, ...crateFalse, ACTIONS_RULES_REQUIRED: "true" },
    ).status,
    1,
  );
  assert.equal(
    run(
      { ...crate, "rust-tests-merge-group": { result: "skipped" } },
      { ...crateFalse, ACTIONS_RULES_REQUIRED: "true" },
    ).status,
    1,
  );
});
