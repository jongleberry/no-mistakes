import { readWorkflow } from "./workflow-contract.mts";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
import YAML from "yaml";
const ci = YAML.parse(
  readFileSync(path.resolve(import.meta.dirname, "../workflows/ci.yml"), "utf8"),
);

test("Tests with coverage waits directly for the JavaScript and Linux API shards", () => {
  assert.equal(ci.jobs["javascript-tests"], undefined);
  assert.equal(ci.jobs["javascript-coverage"], undefined);
  assert.ok(ci.jobs["tests-gate"].needs.includes("javascript-shards"));
  assert.ok(ci.jobs["tests-gate"].needs.includes("linux-api-tests"));
});

test("a Linux retention sweep follows the Linux producers before the native ones finish", () => {
  const sweep = ci.jobs["retain-caches-linux"];
  assert.deepEqual(sweep.needs, [
    "linux-runtime",
    "rust-coverage-build",
    "rust-tests-merge-group-build",
  ]);
  assert.equal(sweep.uses, "./.github/workflows/cache-retention.yml");
  assert.equal(sweep.with.best_effort, true);
  assert.match(sweep.if, /github.event_name == 'push' && github.ref == 'refs\/heads\/main'/);
  assert.match(sweep.if, /contains\(needs\.\*\.result, 'success'\)/);
  assert.ok(!ci.jobs["tests-gate"].needs.includes("retain-caches-linux"));
});

test("one main-only retention job waits for the cache producers without gating tests", () => {
  const retain = ci.jobs["retain-caches"];
  assert.deepEqual(retain.needs, [
    "linux-runtime",
    "native-api-tests",
    "native-api-tests-macos",
    "native-test-build",
    "native-rust-tests-macos",
    "rust-coverage-build",
    "rust-tests-merge-group-build",
  ]);
  assert.match(retain.if, /github.event_name == 'push' && github.ref == 'refs\/heads\/main'/);
  assert.match(retain.if, /contains\(needs\.\*\.result, 'success'\)/);
  for (const producer of ["native-api-tests", "native-api-tests-macos", "native-rust-tests-macos"])
    assert.ok(retain.if.includes(`needs.${producer}.outputs.built == 'true'`));
  assert.equal(retain.uses, "./.github/workflows/cache-retention.yml");
  assert.equal(retain.with.best_effort, true);
  assert.deepEqual(
    Object.keys(ci.jobs).filter((id) => id.startsWith("retain-")),
    ["retain-caches-linux", "retain-caches"],
  );
  assert.ok(!ci.jobs["tests-gate"].needs.includes("retain-caches"));
});

test("Clippy jobs share check metadata while retaining separate lint invocations", () => {
  const rust = ci.jobs["quality-rust"];
  const cache = rust.steps.find(({ name }) => name === "Cache Rust quality artifacts");
  assert.equal(cache.with["env-vars"], "NM_CI_RUST_CACHE_PROFILE");
  assert.equal(
    cache.env.NM_CI_RUST_CACHE_PROFILE,
    "${{ matrix.name == 'validation' && 'validation' || 'clippy-check' }}",
  );
  assert.equal(rust.needs, "changes");
});

test("the source policy job scans committed binaries before installing tooling", () => {
  const steps = ci.jobs["quality-source"].steps.map(({ name }) => name);
  assert.deepEqual(steps.slice(0, 2), ["Checkout", "Check committed binary files"]);
});

test("the standalone library jobs are gone and default features are checked by quality-rust", () => {
  for (const id of ["standalone-build", "standalone-shards", "standalone-pr"]) {
    assert.equal(ci.jobs[id], undefined, id);
    assert.ok(!ci.jobs["tests-gate"].needs.includes(id), id);
  }
  assert.ok(!JSON.stringify(ci).includes("standalone-lib"));
  assert.equal(ci.jobs.changes.outputs["rust-standalone"], undefined);
  assert.ok(!ci.jobs["retain-caches-linux"].needs.includes("standalone-build"));
  assert.ok(!ci.jobs["retain-caches"].needs.includes("standalone-build"));
  const clippy = ci.jobs["quality-rust"].steps.find(
    ({ name }) => name === "default-feature Clippy",
  );
  assert.equal(clippy.run, "cargo clippy --locked -p no-mistakes --all-targets -- -D warnings");
});

test("the merge queue runs Test CI and main pushes keep running to refresh caches", () => {
  assert.deepEqual(ci.on.merge_group, { types: ["checks_requested"] });
  assert.equal(ci.on.schedule, undefined);
  assert.ok(ci.on.push.branches.includes("main"));
  assert.equal(ci.concurrency["cancel-in-progress"], "${{ github.event_name == 'pull_request' }}");
});

test("the merge-queue Rust matrix runs every partition before the required gate", () => {
  const libBuild = ci.jobs["rust-tests-merge-group-build"];
  const integrationBuild = ci.jobs["rust-tests-merge-group-build-integration"];
  const libShards = ci.jobs["rust-tests-merge-group"];
  const integrationShards = ci.jobs["rust-tests-merge-group-integration"];
  assert.equal(libBuild.needs, "changes");
  assert.equal(integrationBuild.needs, "changes");
  assert.deepEqual(libShards.needs, ["changes", "rust-tests-merge-group-build", "rust-test-plan"]);
  assert.deepEqual(integrationShards.needs, [
    "changes",
    "rust-tests-merge-group-build-integration",
    "rust-test-plan",
  ]);
  assert.equal(libShards.strategy["fail-fast"], false);
  assert.equal(integrationShards.strategy["fail-fast"], false);
  assert.deepEqual(libShards.strategy.matrix.shard, [1, 2, 3]);
  assert.deepEqual(integrationShards.strategy.matrix.shard, [1, 2, 3, 4, 5]);
  for (const producer of [libBuild, integrationBuild]) {
    const archive = producer.steps.find(
      ({ name }) => name === "Build and archive merge-queue Rust tests",
    );
    assert.match(archive.run, /rust-merge-queue-shards\.mts archive target\/merge-queue-bundle/);
    const upload = producer.steps.find(({ name }) => name === "Upload merge-queue Rust tests");
    assert.equal(upload.with.overwrite, true);
  }
  for (const [suffix, consumer] of [
    ["", libShards],
    ["-integration", integrationShards],
  ]) {
    const producerId = `rust-tests-merge-group-build${suffix}`;
    const producer = ci.jobs[producerId];
    const upload = producer.steps.find(({ name }) => name === "Upload merge-queue Rust tests");
    const download = consumer.steps.find(({ name }) => name === "Download merge-queue Rust tests");
    assert.equal(download["timeout-minutes"], 5);
    assert.equal(download.run, "python3 .github/scripts/download-rust-test-bundle.py");
    for (const [output, env] of [
      ["artifact-id", "ARTIFACT_ID"],
      ["artifact-digest", "ARTIFACT_DIGEST"],
    ]) {
      assert.equal(
        producer.outputs[output],
        "${{ steps." + upload.id + ".outputs." + output + " }}",
      );
      assert.equal(download.env[env], "${{ needs." + producerId + ".outputs." + output + " }}");
    }
  }
  const libRun = libShards.steps.find(({ name }) => name === "Run Rust tests");
  const intRun = integrationShards.steps.find(({ name }) => name === "Run Rust tests");
  assert.equal(libRun.env.MERGE_QUEUE_GROUP, "lib");
  assert.equal(intRun.env.MERGE_QUEUE_GROUP, "integration");
  assert.match(
    libRun.run,
    /rust-merge-queue-shards\.mts shard target\/merge-queue-bundle \$\{\{ matrix\.shard \}\} 3/,
  );
  assert.match(
    intRun.run,
    /rust-merge-queue-shards\.mts shard target\/merge-queue-bundle \$\{\{ matrix\.shard \}\} 5/,
  );
  for (const jobId of [
    "rust-tests-merge-group-build",
    "rust-tests-merge-group-build-integration",
    "rust-tests-merge-group",
    "rust-tests-merge-group-integration",
  ]) {
    assert.ok(ci.jobs["tests-gate"].needs.includes(jobId), jobId);
  }
  const planJob = ci.jobs["rust-test-plan"];
  assert.deepEqual(planJob.needs, ["changes", "linux-runtime"]);
  assert.match(
    planJob.if,
    /!\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\)/,
  );
  assert.match(
    planJob.steps.at(-1).run,
    /\$EVENT_NAME" != pull_request && "\$EVENT_NAME" != merge_group/,
  );
  assert.equal(
    ci.jobs["rust-coverage-shards"].steps.find(({ name }) => name === "Run Rust tests for coverage")
      .env.CARGO_TEST_PLAN_FILTER,
    "${{ needs.rust-test-plan.outputs.lib-filter }}",
  );
  assert.equal(
    ci.jobs["rust-coverage-shards-integration"].steps.find(
      ({ name }) => name === "Run Rust tests for coverage",
    ).env.CARGO_TEST_PLAN_FILTER,
    "${{ needs.rust-test-plan.outputs.integration-filter }}",
  );
  assert.equal(libRun.env.CARGO_TEST_PLAN_FILTER, "${{ needs.rust-test-plan.outputs.lib-filter }}");
  assert.equal(
    intRun.env.CARGO_TEST_PLAN_FILTER,
    "${{ needs.rust-test-plan.outputs.integration-filter }}",
  );
});

const js = readWorkflow(path.join(import.meta.dirname, "../workflows/javascript-main.yml")).jobs;
const browser = readWorkflow(path.join(import.meta.dirname, "../workflows/browser-main.yml")).jobs[
  "timeout-policy-browser-tests"
];
const setup = "./.github/actions/setup-main-node";

function step(job, name) {
  const found = job.steps.find((item) => item.name === name);
  assert.ok(found, name);
  return found;
}

test("main runs the complete JavaScript and Linux API shard matrices without a change selector", () => {
  for (const id of ["javascript-shards", "linux-api-tests"]) {
    const job = js[id];
    assert.equal(job.if, undefined);
    assert.deepEqual(job.strategy, ci.jobs[id].strategy);
    assert.equal(step(job, "Install dependencies").uses, setup);
  }
  const shards = js["javascript-shards"];
  assert.equal(shards.needs, undefined);
  assert.equal(step(shards, "Install ast-grep").uses, "./.github/actions/install-ast-grep");
  const run = step(shards, "Run plain JavaScript tests");
  assert.equal(run.if, undefined);
  assert.equal(run.run, step(ci.jobs["javascript-shards"], run.name).run);
});

test("Linux API shards consume both binaries built in the same run and keep the CLI contracts", () => {
  const build = js["linux-runtime"];
  assert.equal(build.if, undefined);
  assert.deepEqual(
    build.strategy.matrix.include.map((entry) => entry.role),
    ["cli", "addon"],
  );
  assert.equal(ci.jobs["linux-runtime"].strategy, undefined);
  assert.equal(
    step(ci.jobs["linux-runtime"], "Build Linux CLI").run,
    step(build, "Build Linux CLI").run + " --config .github/ci-analysis-cli.toml",
  );
  assert.equal(
    step(build, "Build Linux N-API addon").run.replace(
      "no-mistakes-napi",
      "no-mistakes-napi --config .github/ci-analysis-cli.toml",
    ),
    step(ci.jobs["linux-runtime"], "Build Linux N-API addon").run,
  );
  const upload = step(build, "Upload Linux runtime");
  assert.equal(upload.with.name, "linux-runtime-${{ matrix.role }}");
  assert.equal(upload.with.path, "${{ matrix.binary }}");
  const api = js["linux-api-tests"];
  assert.equal(api.needs, "linux-runtime");
  assert.equal(api.permissions.actions, "read");
  assert.equal(api.env.NATIVE_API_SHARD, "${{ matrix.shard }}");
  const download = step(api, "Download Linux runtime");
  assert.equal(download.env.NATIVE_RUNTIME_RUN_ID, "${{ github.run_id }}");
  assert.equal(download.run, step(ci.jobs["linux-api-tests"], download.name).run);
  const contracts = (job) => job.steps.filter(({ run }) => run?.startsWith("node --test "));
  assert.deepEqual(contracts(api), contracts(ci.jobs["linux-api-tests"]));
  for (const name of ["Run real N-API API test", "Report real N-API test durations"]) {
    assert.deepEqual(step(api, name), step(ci.jobs["linux-api-tests"], name));
  }
});

test("main runs every timeout-policy browser runtime and records receipts for the push SHA", () => {
  const reference = ci.jobs["timeout-policy-browser-tests"];
  assert.equal(browser.if, undefined);
  assert.equal(browser.needs, undefined);
  assert.deepEqual(browser.strategy, reference.strategy);
  const install = step(browser, "Install dependencies");
  assert.equal(install.uses, setup);
  assert.equal(install.with.runtime, "${{ matrix.runtime }}");
  for (const name of [
    "Install Chromium for timeout-policy browser tests",
    "Run timeout-policy browser tests",
  ]) {
    assert.equal(step(browser, name).if, undefined);
    assert.equal(step(browser, name).run, step(reference, name).run);
  }
  const run = step(browser, "Run timeout-policy browser tests");
  assert.equal(run.env.SDK_CHILD_HEAD_SHA, "${{ github.sha }}");
  const upload = step(browser, "Upload timeout-policy browser lifecycle");
  assert.equal(upload.if, "${{ always() }}");
  assert.equal(upload.with.name, "${{ matrix.artifact }}");
  assert.equal(run.env.SDK_CHILD_RECEIPT_FILE, upload.with.path + "/receipts.jsonl");
});

test("main Node setup uses the selected runtime on retry and leaves cache saves to Test CI", () => {
  const action = readWorkflow(
    path.join(import.meta.dirname, "../actions/setup-main-node/action.yml"),
  );
  const [first, discard, retry, install] = action.runs.steps;
  assert.equal(action.inputs.runtime.default, "node@24");
  assert.equal(first.with.runtime, "${{ inputs.runtime }}");
  assert.equal(first.with["save-cache"], false);
  assert.equal(first["continue-on-error"], true);
  assert.match(discard.run, /setup-pnpm\/store/);
  assert.equal(discard.if, retry.if);
  assert.equal(retry.if, "${{ !cancelled() && steps.setup.outcome == 'failure' }}");
  assert.equal(retry.with.runtime, first.with.runtime);
  assert.equal(retry.with.cache, false);
  assert.equal(retry["continue-on-error"] ?? false, false);
  assert.equal(install.run, "pnpm install --frozen-lockfile --ignore-scripts");
});
