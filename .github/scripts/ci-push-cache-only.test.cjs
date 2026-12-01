const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const YAML = require("yaml");
const ci = YAML.parse(readFileSync(path.resolve(__dirname, "../workflows/ci.yml"), "utf8"));

// docs/development/ci-builds.md: a push run builds and saves caches, nothing else.
const PUSH_JOBS = [
  "ast-analysis",
  "changes",
  "linux-runtime",
  "native-api-tests",
  "native-api-tests-macos",
  "native-rust-tests-macos",
  "native-test-build",
  "quality-rust",
  "quality-source",
  "retain-caches",
  "rust-coverage-build",
  "standalone-build",
];

const expr = (value) =>
  String(value ?? "")
    .replace(/^\s*\$\{\{\s*|\s*\}\}\s*$/g, "")
    .trim();
const statusFunction = (value) => /\b(always|cancelled|failure|success)\(\)/.test(expr(value));
// Only forms that exclude `push` outright; anything else is treated as able to run.
const excludesPush = (value) => {
  const text = expr(value).replace(/\s+/g, " ");
  return [
    /(^|&& )github\.event_name != 'push'( &&|$)/,
    /(^|&& )github\.event_name == 'pull_request' &&/,
    /^github\.event_name == 'workflow_dispatch' &&/,
    /\(github\.event_name == 'pull_request' \|\| github\.event_name == 'merge_group'\)/,
  ].some((pattern) => pattern.test(text));
};

const memo = new Map();
function jobRuns(id) {
  if (memo.has(id)) return memo.get(id);
  const job = ci.jobs[id];
  const needs = [job.needs ?? []].flat();
  const runs =
    !excludesPush(job.if) && (statusFunction(job.if) || needs.every((need) => jobRuns(need)));
  memo.set(id, runs);
  return runs;
}

function stepRuns(job, step) {
  if (excludesPush(step.if)) return false;
  for (const [, id] of expr(step.if).matchAll(/steps\.([\w-]+)\.outcome == 'success'/g)) {
    const upstream = job.steps.find((candidate) => candidate.id === id);
    if (upstream && !stepRuns(job, upstream)) return false;
  }
  return true;
}

const TEST_STEP = /^(Test|Check (?!out)|Enforce|Run (?!isolated Rust quality check))/;
const TEST_COMMAND =
  /\b(node --test|cargo (test|nextest|fmt)|nextest run|ast-grep (test|scan)|vitest|unittest|no-mistakes check|native-test-archive\.cjs run|native-api-shards\.cjs|smoke\.cjs|check-coverage-patch|tests-gate)\b/;
const runningJobs = () => Object.keys(ci.jobs).filter(jobRuns);

test("only the cache-building jobs can run on push", () => {
  assert.deepEqual(runningJobs().sort(), PUSH_JOBS);
});

test("every actions/cache/save step and cache-saving job stays reachable on push to main", () => {
  const saves = [];
  for (const [id, job] of Object.entries(ci.jobs)) {
    for (const step of job.steps ?? []) {
      if (!step.uses?.startsWith("actions/cache/save@")) continue;
      saves.push(`${id}/${step.name}`);
      assert.ok(jobRuns(id), `${id} holds ${step.name} but cannot run on push`);
      assert.ok(stepRuns(job, step), `${id}/${step.name} cannot run on push`);
    }
  }
  assert.ok(saves.length >= 7, `expected the seven workspace cache saves, found ${saves.length}`);
  for (const id of ["native-api-tests", "native-api-tests-macos", "native-rust-tests-macos"])
    assert.ok(jobRuns(id));
  assert.ok(jobRuns("retain-caches"));
  assert.match(ci.jobs["retain-caches"].if, /github\.event_name == 'push'/);
});

test("no test, coverage, or lint step can run on push", () => {
  for (const id of PUSH_JOBS) {
    const job = ci.jobs[id];
    for (const step of job.steps ?? []) {
      if (!stepRuns(job, step)) continue;
      const where = `${id}/${step.name}`;
      if (step.name === "Test frontend memory accounting") {
        // The wheel install must run to fill the cache; its tests must not.
        assert.equal((step.run.match(/GITHUB_EVENT_NAME" != push/g) ?? []).length, 2, where);
        const unguarded = step.run
          .replace(/if \[\[ "\$GITHUB_EVENT_NAME" != push \]\]; then[\s\S]*?\n\s*fi\n/g, "")
          .trim();
        assert.doesNotMatch(unguarded, TEST_COMMAND, where);
        continue;
      }
      if (id === "quality-rust" && step.name === "Run isolated Rust quality check") {
        // Clippy and cargo check build the cache; nextest runs tests.
        assert.match(step.if, /matrix\.name != 'PostgreSQL source identities'/);
        continue;
      }
      // `changes` only computes path scopes; its "Check ..." steps are not checks.
      if (id !== "changes") assert.doesNotMatch(step.name ?? "", TEST_STEP, where);
      assert.doesNotMatch(step.run ?? "", TEST_COMMAND, where);
    }
  }
});

test("the PostgreSQL source identities nextest entry saves no cache on push", () => {
  const cache = ci.jobs["quality-rust"].steps.find(
    ({ name }) => name === "Cache Rust quality artifacts",
  );
  assert.match(
    cache.with["save-if"],
    /github\.event_name != 'push' \|\| matrix\.name != 'PostgreSQL source identities'/,
  );
});

test("aggregate gates skip on push and keep their required-check names", () => {
  assert.equal(ci.jobs.quality.name, "Lint and source checks");
  assert.equal(ci.jobs["tests-gate"].name, "Tests with coverage");
  for (const id of ["quality", "tests-gate"]) assert.ok(excludesPush(ci.jobs[id].if), id);
  for (const event of ["pull_request", "merge_group"])
    for (const id of ["quality", "tests-gate"])
      assert.ok(!/event_name == 'push'/.test(ci.jobs[id].if), `${id} ${event}`);
});

test("push-skipped jobs are not skipped on pull requests or merge groups by the push guard", () => {
  for (const [id, job] of Object.entries(ci.jobs)) {
    const text = expr(job.if);
    if (!text.includes("github.event_name != 'push'")) continue;
    assert.ok(!jobRuns(id), id);
    assert.ok(!text.includes("github.event_name == 'push'"), id);
  }
});

test("push triggers and the cache keys the push jobs restore are unchanged", () => {
  assert.deepEqual(ci.on.push.branches, ["main", "ci/cold-build", "ci/warm-build-*"]);
  assert.deepEqual(ci.on.merge_group, { types: ["checks_requested"] });
});

test("the concurrency comment says a push run only saves caches", () => {
  const source = readFileSync(path.resolve(__dirname, "../workflows/ci.yml"), "utf8");
  assert.match(source, /A push run therefore builds and saves caches only/);
});
