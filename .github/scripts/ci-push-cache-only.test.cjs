const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const YAML = require("yaml");
const ci = YAML.parse(readFileSync(path.resolve(__dirname, "../workflows/ci.yml"), "utf8"));
const consumer = YAML.parse(
  readFileSync(path.resolve(__dirname, "../workflows/consumer-check.yml"), "utf8"),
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
    "Cache Cargo registry sources for check jobs",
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
  assert.ok(cache.with["save-if"].includes("matrix.name != 'PostgreSQL source identities'"));
  assert.match(cache.if, /matrix\.name == 'no-default test check'/);
  assert.match(cache.if, /matrix\.name == 'PostgreSQL source identities'/);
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
  assert.equal(step.run.split(guard).length - 1, 2);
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
  assert.match(expr(ci.jobs["actions-rules-tests"].if), /github\.event_name != 'merge_group'/);
  assert.match(expr(ci.jobs["coverage-patch"].if), /github\.event_name == 'pull_request'/);
  assert.doesNotMatch(expr(ci.jobs["coverage-patch"].if), /merge_group/);
  assert.equal(
    expr(ci.jobs["rust-tests-merge-group"].if),
    "github.event_name != 'pull_request' && !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.rust == 'true'",
  );
  assert.equal(ci.jobs["ast-analysis"].if, undefined);
  assert.match(expr(ci.jobs["tests-gate"].if), /!cancelled\(\)/);
  assert.doesNotMatch(expr(ci.jobs["tests-gate"].if), /merge_group/);
  assert.equal(
    expr(ci.jobs["tests-gate"].steps.at(-1).env.PATCH_REQUIRED),
    "github.event_name == 'pull_request'",
  );
});

test("consumer-check shares one non-cancelling concurrency group on push to main and isolates dispatch", () => {
  assert.equal(consumer.concurrency["cancel-in-progress"], false);
  assert.equal(
    consumer.concurrency.group,
    "${{ github.workflow }}-${{ github.event_name == 'workflow_dispatch' && format('dispatch-{0}', inputs.source_ref || github.run_id) || github.ref }}",
  );
  assert.deepEqual(consumer.on.push.branches, ["main"]);
});

test("consumer check restores the Linux runtime dependency cache saved by Test CI", () => {
  const runtimeJob = ci.jobs["linux-runtime"];
  const consumerJob = consumer.jobs.build;
  const producer = runtimeJob.steps.find(({ name }) => name === "Cache Linux runtime artifacts");
  const restore = consumerJob.steps.find(({ name }) => name === "Restore Test CI Rust cache");

  assert.ok(restore, "consumer build must restore the Test CI cache");
  assert.equal(restore.if, undefined);
  assert.match(restore.uses, /^Swatinem\/rust-cache@[a-f0-9]{40}$/);
  assert.equal(restore.uses, producer.uses);
  assert.equal(consumerJob["runs-on"], runtimeJob["runs-on"]);
  assert.deepEqual(restore.with, { ...producer.with, "save-if": false });
  const producerToolchain = runtimeJob.steps.find(({ name }) => name === "Install Rust");
  const consumerToolchain = consumerJob.steps.find(({ name }) => name === "Install Rust");
  assert.equal(consumerToolchain.uses, producerToolchain.uses);
  assert.deepEqual(consumerToolchain.with, producerToolchain.with);

  const cacheEnvironment = (workflow, job, step) =>
    Object.fromEntries(
      Object.entries({ ...workflow.env, ...job.env, ...step.env }).filter(
        ([name, value]) =>
          String(value ?? "") !== "" && /^(CARGO|CC|CFLAGS|CXX|CMAKE|RUST)/.test(name),
      ),
    );
  assert.deepEqual(
    cacheEnvironment(consumer, consumerJob, restore),
    cacheEnvironment(ci, runtimeJob, producer),
  );
});

test("tests-gate accepts merge_group skips and requires uninstrumented Rust and JS shards", () => {
  const { spawnSync } = require("node:child_process");
  const script = path.resolve(__dirname, "tests-gate.cjs");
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
    "coverage-patch": { result: "skipped" },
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
    "coverage-patch": { result: "success" },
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
  const crate = { ...base, "actions-rules-tests": { result: "skipped" } };
  assert.equal(run(crate, { ACTIONS_RULES_REQUIRED: "true" }).status, 0);
  const dispatch = {
    ...base,
    packages: { result: "success" },
    tests: { result: "skipped" },
    "javascript-coverage": { result: "success" },
    "rust-tests-merge-group": { result: "success" },
    "actions-rules-tests": { result: "success" },
  };
  const env = {
    ACTIONS_RULES_REQUIRED: "true",
    MACOS_EVENT: "workflow_dispatch",
    PATCH_REQUIRED: "false",
  };
  assert.equal(run(dispatch, env).status, 0);
  assert.equal(run({ ...dispatch, "actions-rules-tests": { result: "skipped" } }, env).status, 1);
  assert.equal(
    run(
      { ...pr, "actions-rules-tests": { result: "skipped" } },
      { ...prEnv, ACTIONS_RULES_REQUIRED: "true" },
    ).status,
    1,
  );
  assert.equal(
    run(
      { ...crate, "rust-tests-merge-group": { result: "skipped" } },
      { ACTIONS_RULES_REQUIRED: "true" },
    ).status,
    1,
  );
});
