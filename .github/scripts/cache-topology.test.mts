import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import YAML from "yaml";
const workflow = readFileSync(path.join(import.meta.dirname, "../workflows/ci.yml"), "utf8");
const job = (name) => workflow.split(`\n  ${name}:\n`)[1]?.split(/\n  [a-z][a-z-]*:\n/)[0];
const benchmarkWorkflow = readFileSync(
  path.join(import.meta.dirname, "../workflows/benchmarks.yml"),
  "utf8",
);
const steps = (body) => body.split("      - name: ").slice(1);
const producers = [
  "linux-runtime",
  "native-api-tests",
  "native-api-tests-macos",
  "rust-coverage-build",
  "rust-tests-merge-group-build",
];

test("workspace caches restore on PRs and save only on main or the explicit coverage seed dispatch", () => {
  const model = YAML.parse(workflow);
  const seed = model.on.workflow_dispatch.inputs.seed_coverage_cache;
  assert.equal(seed.type, "boolean");
  assert.equal(seed.default, false);
  for (const name of producers) {
    const jobSteps = model.jobs[name].steps;
    const restore = jobSteps.find((step) => step.uses?.startsWith("actions/cache/restore@"));
    const save = jobSteps.find((step) => step.uses?.startsWith("actions/cache/save@"));
    assert.ok(restore && save, name);
    const restoreRef = restore.uses.match(/^actions\/cache\/restore@([a-f0-9]{40})$/)[1];
    const saveRef = save.uses.match(/^actions\/cache\/save@([a-f0-9]{40})$/)[1];
    assert.equal(restoreRef, saveRef, name);
    assert.match(restore.if, /env.COLD_BUILD != 'true'/);
    assert.doesNotMatch(restore.if, /github.ref/);

    let saveGuard = save.if;
    let expectedRef = "github.ref == 'refs/heads/main'";
    if (name === "rust-coverage-build") {
      const trim = jobSteps.find((step) => step.id === "trim-coverage-cache");
      assert.equal(save.if, "${{ steps.trim-coverage-cache.outcome == 'success' }}");
      assert.ok(jobSteps.indexOf(trim) < jobSteps.indexOf(save));
      saveGuard = trim.if;
      expectedRef = `(${expectedRef} || (github.event_name == 'workflow_dispatch' && inputs.seed_coverage_cache))`;
    } else if (name === "rust-tests-merge-group-build") {
      const trim = jobSteps.find((step) => step.id === "trim-merge-queue-cache");
      assert.equal(save.if, "${{ steps.trim-merge-queue-cache.outcome == 'success' }}");
      assert.ok(jobSteps.indexOf(trim) < jobSteps.indexOf(save));
      saveGuard = trim.if;
    }
    assert.ok(saveGuard.includes(expectedRef), name);
    assert.match(saveGuard, /success\(\)/);
    assert.match(saveGuard, /env.COLD_BUILD != 'true'/);
    assert.match(saveGuard, /outputs.cache-hit != 'true'/);
    assert.match(save.with.key, /\$\{\{ steps\.[a-z-]+\.outputs\.cache-primary-key \}\}/);
    assert.equal(restore.with.path, save.with.path);
    const capture = jobSteps.findIndex((step) =>
      step.run?.includes("cargo-cache-inputs.mts capture"),
    );
    assert.ok(capture >= 0 && capture < jobSteps.indexOf(save), name);
    assert.doesNotMatch(restore.with.path, /profraw|profdata/);
  }
  assert.doesNotMatch(workflow, /uses: actions\/cache@[a-f0-9]{40}/);
});

test("every verified workspace cache save is nonfatal within its 3-minute budget", () => {
  const jobs = YAML.parse(workflow).jobs;
  const saveJobs = [];
  for (const [jobName, jobConfig] of Object.entries(jobs)) {
    for (const step of jobConfig.steps ?? []) {
      if (step.name !== "Save verified workspace artifacts") continue;
      saveJobs.push(jobName);
      assert.match(step.uses, /^actions\/cache\/save@[a-f0-9]{40}$/, jobName);
      assert.equal(step["continue-on-error"], true, jobName);
      assert.equal(step["timeout-minutes"], 3, jobName);
    }
  }
  assert.deepEqual(saveJobs, producers);
});

test("the macOS runtime snapshot prefers CGU64, then falls back across manifest changes", () => {
  for (const name of ["native-api-tests-macos"]) {
    const restore = steps(job(name)).find((step) => /uses: actions\/cache\/restore@/.test(step));
    assert.match(restore, /key: [^\n]+-cgu64-\$\{\{ hashFiles\('crates\/\*\*\/\*\.rs'\) \}\}/);
    const fallback = restore
      .match(/restore-keys: \|\n([\s\S]*?)\n          path:/)[1]
      .trim()
      .split("\n");
    assert.match(fallback[0], /-cgu64-$/);
    assert.equal(fallback.length, 2);
    assert.doesNotMatch(fallback[1], /hashFiles/);
    assert.match(fallback[1], /matrix.target.*cachekey.*env.RUSTFLAGS/);
    assert.match(fallback[0], /hashFiles\('Cargo.toml'/);
  }
});

test("macOS Rust tests use a best-effort dependency cache and retain inventory after testing", () => {
  const { steps } = YAML.parse(workflow).jobs["native-rust-tests-macos"];
  assert.ok(steps.every(({ uses }) => !uses?.startsWith("actions/cache/")));
  const cache = steps.find(({ name }) => name === "Cache Cargo dependencies");
  assert.match(cache.uses, /^Swatinem\/rust-cache@/);
  assert.equal(cache["continue-on-error"], true);
  assert.equal(cache["timeout-minutes"], 3);
  assert.equal(cache.with["shared-key"], "native-rust-tests-v1-aarch64-apple-darwin");
  assert.equal(cache.with["cache-targets"], true);
  assert.equal(cache.with["cache-workspace-crates"], false);
  const run = steps.find(({ id }) => id === "native-rust-tests");
  const inventory = steps.find(
    ({ name }) => name === "Retain native Rust case execution inventory",
  );
  assert.ok(steps.indexOf(cache) < steps.indexOf(run));
  assert.ok(steps.indexOf(run) < steps.indexOf(inventory));
  assert.match(inventory.if, /steps\.native-rust-tests\.outcome != 'skipped'/);
  const setup = steps.find(({ id }) => id === "pnpm-setup");
  const retry = steps.find(({ id }) => id === "pnpm-retry");
  const diagnostics = steps.find(({ name }) => name === "Test native build diagnostics");
  assert.ok(steps.indexOf(inventory) < steps.indexOf(setup));
  assert.ok(steps.indexOf(setup) < steps.indexOf(retry));
  assert.ok(steps.indexOf(retry) < steps.indexOf(diagnostics));
  assert.match(setup.if, /!cancelled\(\)/);
  assert.match(diagnostics.if, /!cancelled\(\)/);
  assert.match(diagnostics.if, /steps\.pnpm-retry\.outcome == 'success'/);
});

test("dependency caches are main-only, dependency-only and shared across compatible Linux roles", () => {
  const jobs = YAML.parse(workflow).jobs;
  const dependencyCaches = Object.entries(jobs).flatMap(([jobName, { steps = [] }]) =>
    steps
      .filter(({ uses }) => uses?.startsWith("Swatinem/rust-cache@"))
      .map((step) => ({ jobName, step })),
  );
  assert.ok(dependencyCaches.length > 0);
  for (const { jobName, step } of dependencyCaches) {
    assert.equal(step.with["cache-workspace-crates"], false);
    const expectedSaveIf =
      jobName === "packages" ? false : "${{ github.ref == 'refs/heads/main' }}";
    assert.equal(step.with["save-if"], expectedSaveIf, jobName);
    assert.match(step.if, /env.COLD_BUILD != 'true'/);
  }
  for (const name of ["packages", "linux-runtime"])
    assert.match(job(name), /shared-key: linux-runtime-v1/);
  assert.match(job("quality-rust"), /rust-quality-validation-v1/);
  assert.match(job("quality-rust"), /linux-runtime-v1/);
  assert.doesNotMatch(job("quality-rust"), /Cache Cargo registry sources for check jobs/);
  assert.match(job("quality-rust"), /Check Rust formatting/);
  assert.match(job("quality-rust"), /RUSTFLAGS: -D warnings --cfg coverage/);
  assert.match(job("docs-tests"), /shared-key: rust-doctests-v1/);
  for (const name of [
    "native-api-tests",
    "native-api-tests-macos",
    "rust-coverage-build",
    "rust-coverage-build-integration",
  ]) {
    const registry = jobs[name].steps.find(({ name }) => name === "Cache Cargo registry sources");
    assert.ok(registry, name);
    assert.equal(registry.with["shared-key"], "cargo-registry-v1-${{ hashFiles('Cargo.lock') }}");
    assert.equal(registry.with["add-rust-environment-hash-key"], false);
    assert.equal(registry.with["cache-bin"], false);
    assert.equal(registry.with["cache-targets"], false);
  }
  assert.match(workflow.split("\njobs:")[0], /CARGO_INCREMENTAL: "0"/);
});

test("benchmark PRs use artifact transport while main may save and probe the handoff cache", () => {
  const body = benchmarkWorkflow.split("\n  bench:\n")[1].split(/\n  [a-z][a-z-]*:\n/)[0];
  for (const name of ["Cache benchmark executables", "Confirm exact benchmark cache is available"])
    assert.match(
      body.split(`- name: ${name}\n`)[1].split("\n      - name:")[0],
      /if: \$\{\{ github.ref == 'refs\/heads\/main' \}\}/,
    );
  assert.match(body, /name: Upload benchmark executables/);
  assert.match(body, /name: Require an available benchmark transport/);
});

test("pnpm stores restore on PRs but save only on main", () => {
  const setups = steps(workflow).filter((step) => /uses: pnpm\/setup@/.test(step));
  const retries = setups.filter((step) =>
    /if: .*steps\.pnpm-setup\.outcome == 'failure'/.test(step),
  );
  const firsts = setups.filter((step) => !retries.includes(step));
  assert.equal(setups.length, 16);
  assert.equal(firsts.length, retries.length);
  for (const step of firsts) {
    assert.match(step, /cache: true/);
    assert.match(step, /save-cache: \$\{\{ github.ref == 'refs\/heads\/main' \}\}/);
    assert.doesNotMatch(
      step.replace("!(github.event_name == 'push' && github.ref == 'refs/heads/main')", ""),
      /if:.*github.ref/,
    );
  }
  for (const step of retries) {
    assert.match(step, /cache: false/);
    // An unresolved lockfile path makes pnpm/setup skip its lockfile-verification cache restore too.
    assert.match(step, /cache-dependency-path: \.github\/pnpm-lockfile-cache-disabled\n/);
    assert.doesNotMatch(step, /cache: true/);
    assert.doesNotMatch(step, /save-cache/);
  }
});

test("coverage retries overwrite both shard diagnostics artifacts", () => {
  const { jobs } = YAML.parse(workflow);
  for (const id of ["rust-coverage-shards", "rust-coverage-shards-integration"]) {
    const artifact = jobs[id].steps.find(
      ({ name }) => name === "Retain profiles and execution diagnostics",
    );
    assert.equal(artifact.with.overwrite, true, id);
  }
});

test("setup-bun disables caching in ci.yml and javascript-main.yml", () => {
  for (const relPath of ["../workflows/ci.yml", "../workflows/javascript-main.yml"]) {
    const parsed = YAML.parse(readFileSync(path.join(import.meta.dirname, relPath), "utf8"));
    const bunSteps = Object.values(parsed.jobs ?? {}).flatMap((job) =>
      (job.steps ?? []).filter((step) => step.uses?.startsWith("oven-sh/setup-bun@")),
    );
    assert.ok(bunSteps.length > 0, relPath);
    for (const step of bunSteps) {
      assert.equal(step.with?.["no-cache"], true, relPath);
    }
  }
});
