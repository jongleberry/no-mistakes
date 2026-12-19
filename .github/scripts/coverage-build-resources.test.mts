import assert from "node:assert/strict";
import extractorsJson from "../../fixtures/ci-coverage-cache/extractors.json" with { type: "json" };
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { capture, manifestName } from "./cargo-cache-inputs.mts";
import { discard, isCacheExtractor } from "./discard-coverage-cache.mts";
import { readWorkflow, workflowJob } from "./workflow-contract.mts";
import evidence from "./fixtures/coverage-build-resources.json" with { type: "json" };
const root = join(import.meta.dirname, "../..");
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
  const wrapper = readFileSync(join(import.meta.dirname, "coverage-rustc.sh"), "utf8");
  assert.match(wrapper, /--crate-name.*no_mistakes/);
  assert.match(wrapper, /exec flock /);
  assert.doesNotMatch(producer, /CARGO_PROFILE_|link-arg|--no-default-features/);
  const archive = readFileSync(join(import.meta.dirname, "rust-coverage-shards.mts"), "utf8");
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
    /bash \.github\/scripts\/with-resource-samples.sh node \.github\/scripts\/rust-coverage-shards.mts archive target\/coverage-bundle/,
  );
  assert.ok(
    producer.indexOf("cargo llvm-cov show-env") < producer.indexOf("with-resource-samples.sh"),
  );
  const sampler = readFileSync(join(import.meta.dirname, "with-resource-samples.sh"), "utf8");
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

test("both coverage producers reuse only compatible dependency builds", () => {
  const { jobs } = readWorkflow(join(root, ".github/workflows/ci.yml"));
  for (const name of ["rust-coverage-build", "rust-coverage-build-integration"]) {
    const { with: cache } = jobs[name].steps.find((step) => step.id === "coverage-workspace-cache");
    const hashes = [...cache.key.matchAll(/hashFiles\(([^)]*)\)/g)].map((match) => match[1]);
    assert.deepEqual(hashes, [
      "'Cargo.toml', 'Cargo.lock', 'rust-toolchain.toml', '.cargo/config.toml', 'crates/**/Cargo.toml'",
      "'.github/scripts/coverage-rustc.sh', '.github/scripts/rust-coverage-shards.mts'",
      "'crates/**/*.rs'",
    ]);
    const prefixes = cache["restore-keys"].trim().split("\n");
    assert.equal(prefixes.length, 1);
    const [sourceFallback] = prefixes;
    const sourceHash = `\${{ hashFiles(${hashes[2]}) }}`;
    assert.match(sourceFallback, /^coverage-workspace-v3-/);
    assert.equal(cache.key, `${sourceFallback}${sourceHash}`);
    assert.match(sourceFallback, /steps\.coverage-compiler\.outputs\.digest/);
    assert.match(sourceFallback, /env\.RUSTFLAGS/);
    const steps = jobs[name].steps;
    const compiler = steps.find((step) => step.id === "coverage-compiler");
    const tools = steps.find((step) => step.name === "Install Rust coverage tools");
    assert.equal(compiler.env.COVERAGE_TOOLS, tools.with.tool);
    assert.match(compiler.run, /rustc -vV.*COVERAGE_TOOLS.*CARGO_INCREMENTAL.*sha256sum/);
    const integration = jobs["rust-coverage-build-integration"].steps;
    const seed = integration.find((step) => step.id === "seed-coverage-dependencies");
    assert.equal(seed.with.path, cache.path);
    assert.equal(
      cache.key,
      integration.find((step) => step.id === "coverage-workspace-cache").with.key,
    );
    assert.match(seed.if, /prepare-coverage-dependencies.outcome == 'success'/);
    const prepare = integration.find((step) => step.id === "prepare-coverage-dependencies");
    assert.match(prepare.if, /!steps.coverage-workspace-cache.outputs.cache-matched-key/);
    assert.match(prepare.run, /drop-rust-test-executables.*--include-profile-binaries/);
    assert.ok(!cache["restore-keys"].includes(hashes[2]));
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
    const verify = steps[restore + 1];
    assert.equal(verify.id, "coverage-cache-inputs");
    assert.match(verify.if, /outcome == 'success' && .*outputs\.cache-matched-key/);
    assert.equal(verify["continue-on-error"], true, name);
    assert.equal(verify["timeout-minutes"], 2, name);
    const cleanup = steps[restore + 2];
    assert.match(cleanup.if, /!cancelled\(\)/);
    assert.match(cleanup.if, /outcome != 'skipped'/);
    assert.match(cleanup.if, /outcome != 'success' \|\|/);
    assert.match(cleanup.if, /!steps\.coverage-workspace-cache\.outputs\.cache-matched-key/);
    assert.match(cleanup.if, /steps\.coverage-cache-inputs\.outcome == 'failure'/);
    assert.equal(cleanup.run, "node .github/scripts/discard-coverage-cache.mts");
    assert.equal(steps[restore + 3].name, "Install Rust coverage tools");
    const build = steps.find((step) => step.name === "Build and archive instrumented Rust tests");
    assert.doesNotMatch(build.if, /coverage-(workspace-cache|cache-inputs)/);
  }
  const steps = jobs["rust-coverage-build"].steps;
  const trim = steps.findIndex((step) => step.id === "trim-coverage-cache");
  assert.equal(steps[trim - 2].name, "Build and archive instrumented Rust tests");
  assert.equal(steps[trim - 1].name, "Stage instrumented library test executable");
  assert.match(steps[trim].run, /drop-rust-test-executables\.sh.*--include-profile-binaries/);
  assert.match(steps[trim + 1].if, /trim-coverage-cache\.outcome == 'success'/);
  const key = steps.find((step) => step.id === "coverage-library-key");
  assert.match(key.if, /coverage-workspace-cache.outputs.cache-hit == 'true'/);
  assert.match(key.if, /steps\.coverage-cache-inputs\.outputs\.verified == 'true'/);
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

test(
  "missing or rejected compiler-input manifests discard the extracted coverage cache",
  {
    skip: process.platform !== "linux",
  },
  () => {
    const { jobs } = readWorkflow(join(root, ".github/workflows/ci.yml"));
    const library = jobs["rust-coverage-build"].steps;
    const integration = jobs["rust-coverage-build-integration"].steps;
    const verify = library.find((step) => step.id === "coverage-cache-inputs");
    const cleanup = library.find((step) => step.name === "Discard unusable coverage cache restore");
    assert.deepEqual(
      integration.find((step) => step.id === verify.id),
      verify,
    );
    assert.deepEqual(
      integration.find((step) => step.name === cleanup.name),
      cleanup,
    );

    const scratch = mkdtempSync(join(tmpdir(), "coverage-inputs-"));
    const workspace = join(scratch, "workspace");
    const runnerTemp = join(scratch, "runner");
    const target = join(workspace, "target/coverage/target");
    const sidecar = join(runnerTemp, "nm-coverage-cargo-inputs");
    try {
      cpSync(join(root, "test-cases/cargo-cache-inputs/workspace"), workspace, { recursive: true });
      for (const args of [
        ["init", "--quiet", "--template="],
        ["add", "."],
      ]) {
        const git = spawnSync("git", ["-C", workspace, ...args], { encoding: "utf8" });
        assert.equal(git.status, 0, git.stderr);
      }
      capture(workspace, sidecar);
      const targetFixture = join(root, "fixtures/rust-drop-test-executables/legacy/target");
      cpSync(targetFixture, target, { recursive: true });

      const env = {
        ...process.env,
        GITHUB_WORKSPACE: workspace,
        RUNNER_TEMP: runnerTemp,
        CARGO_TARGET_DIR: target,
      };
      const runValidation = (output) =>
        spawnSync("bash", ["-e", "-c", verify.run], {
          cwd: root,
          env: { ...env, GITHUB_OUTPUT: output },
          encoding: "utf8",
        });
      const acceptedOutput = join(scratch, "accepted-output");
      const accepted = runValidation(acceptedOutput);
      assert.equal(accepted.status, 0, accepted.stderr);
      assert.equal(readFileSync(acceptedOutput, "utf8"), "verified=true\n");
      assert.equal(existsSync(join(target, "debug")), true);
      assert.equal(existsSync(join(sidecar, manifestName)), true);

      rmSync(join(sidecar, manifestName));
      const missingOutput = join(scratch, "missing-output");
      const missing = runValidation(missingOutput);
      assert.equal(missing.status, 0, missing.stderr);
      assert.equal(
        existsSync(missingOutput),
        false,
        "a missing manifest must leave verification unset",
      );
      assert.equal(existsSync(join(target, "debug")), false);

      cpSync(targetFixture, target, { recursive: true });
      capture(workspace, sidecar);
      const changedSource = join(workspace, "src/lib.rs");
      rmSync(changedSource);
      mkdirSync(changedSource);
      const rejectedOutput = join(scratch, "rejected-output");
      const rejected = runValidation(rejectedOutput);
      assert.equal(rejected.status, 0, rejected.stderr);
      assert.equal(existsSync(rejectedOutput), false);
      assert.equal(existsSync(join(target, "debug")), false);
      assert.equal(existsSync(join(sidecar, manifestName)), false);
      assert.equal(existsSync(changedSource), true);
    } finally {
      rmSync(scratch, { recursive: true, force: true });
    }
  },
);

test("only the timed-out workspace cache extractor matches the hosted process arguments", () => {
  const { cases, workspace, runnerTemp } = extractorsJson;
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
    const command = join(import.meta.dirname, "discard-coverage-cache.mts");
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

test("discard supports the merge-queue workspace layout and rejects invalid inputs", async () => {
  const scratch = mkdtempSync(join(tmpdir(), "mq-discard-"));
  try {
    const runnerTemp = join(scratch, "runner-temp");
    const target = join(scratch, "target/merge-queue/target");
    mkdirSync(join(target, "debug"), { recursive: true });
    mkdirSync(join(runnerTemp, "nm-merge-queue-cargo-inputs"), { recursive: true });
    writeFileSync(join(target, ".rustc_info.json"), "{}");
    await discard(
      {
        GITHUB_WORKSPACE: scratch,
        RUNNER_TEMP: runnerTemp,
        CARGO_TARGET_DIR: target,
      },
      "merge-queue",
    );
    assert.equal(existsSync(join(target, "debug")), false);
    assert.equal(existsSync(join(target, ".rustc_info.json")), false);
    assert.equal(existsSync(join(runnerTemp, "nm-merge-queue-cargo-inputs")), false);
    await assert.rejects(() => discard({}, "unknown-kind"), /Unknown cache discard layout/);
    await assert.rejects(
      () =>
        discard(
          { GITHUB_WORKSPACE: scratch, RUNNER_TEMP: runnerTemp, CARGO_TARGET_DIR: "/bad" },
          "merge-queue",
        ),
      /Expected the hosted Rust merge-queue workspace and target/,
    );
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});
