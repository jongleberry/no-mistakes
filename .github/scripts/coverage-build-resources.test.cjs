const assert = require("node:assert/strict");
const { spawn, spawnSync } = require("node:child_process");
const { once } = require("node:events");
const { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync } = require("node:fs");
const { tmpdir } = require("node:os");
const { join } = require("node:path");
const { test } = require("node:test");
const { isCacheExtractor } = require("./discard-coverage-cache.cjs");
const { readWorkflow, workflowJob } = require("./workflow-contract.cjs");
const evidence = require("./fixtures/coverage-build-resources.json");
const root = join(__dirname, "../..");
const workflow = readFileSync(join(root, ".github/workflows/ci.yml"), "utf8");
const producer = workflowJob(workflow, "rust-coverage-build");

test("instrumented compilation bounds Cargo jobs and serializes the largest units", () => {
  const { pullRequest, other } = evidence.cargoBuildJobs;
  assert.ok(pullRequest <= evidence.runnerCpus && other < pullRequest);
  const settings = producer.split("    steps:\n")[0];
  assert.ok(
    settings.includes(
      `CARGO_BUILD_JOBS: \${{ vars.${evidence.cargoBuildJobsVariable} || (github.event_name == 'pull_request' && '${pullRequest}' || '${other}') }}`,
    ),
  );
  const integration = workflowJob(workflow, "rust-coverage-build-integration");
  assert.ok(
    integration
      .split("    steps:\n")[0]
      .includes(`CARGO_BUILD_JOBS: "${evidence.integrationCargoBuildJobs}"`),
  );
  assert.match(
    producer,
    /RUSTC_WRAPPER: \$\{\{ format\('\{0\}\/\.github\/scripts\/coverage-rustc\.sh'/,
  );
  const wrapper = readFileSync(join(__dirname, "coverage-rustc.sh"), "utf8");
  assert.match(wrapper, /--crate-name.*no_mistakes/);
  assert.match(wrapper, /exec flock /);
  assert.doesNotMatch(producer, /CARGO_PROFILE_|link-arg|--no-default-features/);
  const archive = readFileSync(join(__dirname, "rust-coverage-shards.cjs"), "utf8");
  for (const flag of ["--locked", "--workspace", "--all-features", "--lib", "--bins", "--tests"])
    assert.ok(archive.includes(`"${flag}"`), flag);
  assert.match(producer, /source <\(cargo llvm-cov show-env --sh\)/);
});

test("coverage builds retain memory-pressure and exact cache restoration diagnostics", () => {
  assert.match(
    producer,
    /CACHE_MATCHED_KEY: \$\{\{ steps\.coverage-workspace-cache\.outcome == .success. && steps\.coverage-workspace-cache\.outputs\.cache-matched-key /,
  );
  assert.match(
    producer,
    /CACHE_PRIMARY_KEY: \$\{\{ steps.coverage-workspace-cache.outputs.cache-primary-key \}\}/,
  );
  assert.match(producer, /printf 'coverage cache:/);
  assert.match(producer, /free -m/);
  assert.match(producer, /rustc -vV/);
  assert.match(producer, /Instrumented RUSTFLAGS=/);
  assert.match(
    producer,
    /bash \.github\/scripts\/with-resource-samples.sh node \.github\/scripts\/rust-coverage-shards.cjs archive target\/coverage-bundle/,
  );
  assert.ok(
    producer.indexOf("cargo llvm-cov show-env") < producer.indexOf("with-resource-samples.sh"),
  );
  const sampler = readFileSync(join(__dirname, "with-resource-samples.sh"), "utf8");
  for (const metric of [
    "peak_used_mib",
    "peak_top_rss_mib",
    "mem_available_mib",
    "swap_free_mib",
    "oom_kills",
    "memory_full_avg10",
    "top_rss",
  ])
    assert.ok(sampler.includes(metric), metric);
});

test("only the proven intermittent historical Actions page is exempt from Lychee", () => {
  const patterns = readFileSync(join(root, ".lycheeignore"), "utf8")
    .split(/\r?\n/)
    .filter((line) => line && !line.startsWith("#"))
    .map((line) => new RegExp(line));
  assert.equal(patterns.filter((pattern) => pattern.test(evidence.historicalActionsUrl)).length, 1);
  for (const url of evidence.mustRemainChecked)
    assert.equal(
      patterns.some((pattern) => pattern.test(url)),
      false,
      url,
    );
});

test("PR coverage falls back only across source changes in trimmed caches", () => {
  const { jobs } = readWorkflow(join(root, ".github/workflows/ci.yml"));
  for (const name of ["rust-coverage-build", "rust-coverage-build-integration"]) {
    const { with: cache } = jobs[name].steps.find((step) => step.id === "coverage-workspace-cache");
    const hashes = [...cache.key.matchAll(/hashFiles\(([^)]*)\)/g)].map((match) => match[1]);
    assert.deepEqual(hashes, [
      "'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml', 'crates/**/Cargo.toml'",
      "'crates/**/*.rs'",
    ]);
    const prefixes = cache["restore-keys"].split(/\n(?=\$\{\{)/);
    assert.equal(prefixes.length, 2);
    const [sourceFallback, manifestFallback] = prefixes;
    const manifestHash = `-\${{ hashFiles(${hashes[0]}) }}-`;
    assert.match(sourceFallback, /^coverage-workspace-v3-/);
    assert.equal(sourceFallback, `${cache.key.split(manifestHash)[0]}${manifestHash}`);
    assert.match(
      manifestFallback,
      /^\$\{\{ github\.event_name != 'pull_request' &&\s*format\('coverage-workspace-v3-.*\|\| '' \}\}$/s,
    );
    assert.doesNotMatch(manifestFallback, /hashFiles/);
    assert.ok(!cache["restore-keys"].includes(hashes[1]));
  }
});

test("coverage cache restore is bounded and optional in both producers", () => {
  const { jobs } = readWorkflow(join(root, ".github/workflows/ci.yml"));
  for (const name of ["rust-coverage-build", "rust-coverage-build-integration"]) {
    const steps = jobs[name].steps;
    const restore = steps.findIndex((step) => step.id === "coverage-workspace-cache");
    assert.ok(restore >= 0, name);
    assert.equal(steps[restore]["continue-on-error"], true, name);
    assert.equal(steps[restore]["timeout-minutes"], 3, name);
    assert.match(steps[restore + 1].if, /!cancelled\(\)/);
    assert.match(steps[restore + 1].if, /outcome != 'skipped'/);
    assert.match(steps[restore + 1].if, /outcome != 'success' \|\|/);
    assert.match(
      steps[restore + 1].if,
      /!steps\.coverage-workspace-cache\.outputs\.cache-matched-key/,
    );
    assert.equal(steps[restore + 1].run, "node .github/scripts/discard-coverage-cache.cjs");
    assert.equal(steps[restore + 2].name, "Install Rust coverage tools");
    const build = steps.find((step) => step.name === "Build and archive instrumented Rust tests");
    assert.doesNotMatch(build.if, /coverage-workspace-cache/);
  }
  const steps = jobs["rust-coverage-build"].steps;
  const trim = steps.findIndex((step) => step.id === "trim-coverage-cache");
  assert.equal(steps[trim - 2].name, "Build and archive instrumented Rust tests");
  assert.equal(steps[trim - 1].name, "Stage instrumented library test executable");
  assert.match(steps[trim].run, /drop-rust-test-executables\.sh.*--include-profile-binaries/);
  assert.match(steps[trim + 1].if, /trim-coverage-cache\.outcome == 'success'/);
  const key = steps.find((step) => step.id === "coverage-library-key");
  assert.match(key.if, /coverage-workspace-cache.outputs.cache-hit == 'true'/);
  const library = steps.find((step) => step.id === "coverage-library-executable");
  assert.match(library.if, /coverage-library-key.outcome == 'success'/);
  assert.equal(library["continue-on-error"], true);
  assert.equal(library.with["restore-keys"], undefined);
  const stage = steps.find((step) => step.id === "stage-coverage-library");
  assert.match(stage.if, /inputs.seed_coverage_cache/);
  assert.doesNotMatch(stage.if, /workspace-cache.outputs.cache-hit != 'true'/);
  assert.match(stage.run, /cmp -s/);
  const save = steps.find((step) => step.name === "Save instrumented library test executable");
  assert.equal(save.with.path, library.with.path);
  assert.match(library.with.key, /coverage-library-key.outputs.key/);
  assert.match(save.with.key, /stage-coverage-library.outputs.key/);
  assert.match(
    save.if,
    /coverage-library-key.outputs.key == steps.stage-coverage-library.outputs.key/,
  );
  assert.match(save.if, /save-coverage-workspace.outcome == 'success'/);
});

test("only the timed-out workspace cache extractor matches the hosted process arguments", () => {
  const {
    cases,
    workspace,
    runnerTemp,
  } = require("../../fixtures/ci-coverage-cache/extractors.json");
  for (const { args, expected } of cases)
    assert.equal(isCacheExtractor(args, workspace, runnerTemp), expected, JSON.stringify(args));
});

test(
  "fallback stops a live extractor before it discards the partial target",
  {
    skip: process.platform !== "linux",
    timeout: 5000,
  },
  async () => {
    const scratch = mkdtempSync(join(tmpdir(), "coverage-restore-"));
    const runnerTemp = join(scratch, "runner temp");
    const workspace = join(scratch, "workspace");
    const target = join(workspace, "target/coverage/target");
    const folder = join(runnerTemp, "34a1c6da-4646-4a0b-b444-d42277cf6b94");
    const archive = join(folder, "cache.tzst");
    const command = join(__dirname, "discard-coverage-cache.cjs");
    let child;
    try {
      mkdirSync(folder, { recursive: true });
      cpSync(join(root, "fixtures/ci-coverage-cache/blocked-extractor.sh"), archive);
      cpSync(join(root, "fixtures/rust-drop-test-executables/legacy/target"), target, {
        recursive: true,
      });
      child = spawn("bash", [
        "-c",
        'exec -a /usr/bin/tar bash "$@"',
        "extractor",
        "-xf",
        archive,
        "-P",
        "-C",
        workspace,
        "--use-compress-program",
        "unzstd",
      ]);
      const exited = once(child, "exit");
      const [ready] = await once(child.stdout, "data");
      assert.match(ready.toString(), /ready/);
      const result = spawnSync(process.execPath, [command], {
        env: {
          ...process.env,
          GITHUB_WORKSPACE: workspace,
          RUNNER_TEMP: runnerTemp,
          CARGO_TARGET_DIR: target,
        },
        encoding: "utf8",
      });
      assert.equal(result.status, 0, result.stderr);
      assert.match(result.stdout, /Stopped unfinished coverage cache extraction/);
      assert.equal(existsSync(join(target, "debug")), false);
      assert.deepEqual(await exited, [null, "SIGKILL"]);
    } finally {
      child?.kill("SIGKILL");
      rmSync(scratch, { recursive: true, force: true });
    }
  },
);
