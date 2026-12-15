import { readWorkflow, workflowJob, workflowGateCommand } from "./workflow-contract.mts";
import assert from "node:assert/strict";
import { docsOnly, isDocsOnlyPath } from "./docs-only-scope.mts";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import { test } from "node:test";
const root = path.resolve(import.meta.dirname, "../..");
const workflow = readFileSync(path.join(root, ".github/workflows/ci.yml"), "utf8");
const job = (name) => workflowJob(workflow, name);
const benchmarkWorkflow = readFileSync(path.join(root, ".github/workflows/benchmarks.yml"), "utf8");
const results = JSON.parse(
  readFileSync(path.join(root, "test-cases/ci-speed/fixture/aggregate-results.json"), "utf8"),
);

test("CI reports and gates stop on workflow cancellation and still run after failures", () => {
  for (const name of ["quality", "tests-gate"]) {
    assert.match(
      job(name),
      /^    if: \$\{\{ !\(github\.event_name == 'push' && github\.ref == 'refs\/heads\/main'\) && !cancelled\(\) \}\}$/m,
      name,
    );
  }
  assert.match(
    job("javascript-coverage"),
    /^    if: \$\{\{ github\.event_name == 'pull_request' && !cancelled\(\) && needs\.changes\.outputs\.docs-only != 'true' && needs\.changes\.outputs\.internal-rust != 'true' \}\}$/m,
    "javascript-coverage",
  );
  assert.match(
    workflowJob(benchmarkWorkflow, "benchmark-gate"),
    /^    if: \$\{\{ !cancelled\(\) \}\}$/m,
    "benchmark-gate",
  );
  for (const name of ["bench", "benchmark-shards", "frontend-lifecycle-smoke", "benchmark-gate"]) {
    assert.throws(() => job(name), `${name} must not remain in ci.yml`);
  }
});

test("JavaScript coverage rejects any unsuccessful shard result", () => {
  const step = job("javascript-coverage").split("      - name: Require all JavaScript shards\n")[1];
  assert.ok(step);
  const script = step.match(/^        run: (.+)$/m)[1];
  for (const fixture of results) {
    const child = spawnSync("bash", ["-eu", "-c", script], {
      env: { ...process.env, SHARDS: fixture.result },
    });
    assert.equal(child.status, fixture.exit, fixture.result);
  }
});

test("Rust tests and coverage rejects any unsuccessful required producer or shard", () => {
  const step = job("tests").split(
    "      - name: Require successful Rust producer and all test shards\n",
  )[1];
  assert.ok(step);
  const script = readWorkflow(path.join(root, ".github/workflows/ci.yml")).jobs.tests.steps.find(
    (step) => step.name === "Require successful Rust producer and all test shards",
  ).run;
  const passed = {
    BUILD_RESULT: "success",
    SHARD_RESULT: "success",
    INTEGRATION_BUILD_RESULT: "success",
    INTEGRATION_SHARD_RESULT: "success",
  };
  for (const split of ["false", "true"]) {
    for (const dependency of Object.keys(passed)) {
      for (const fixture of results) {
        const child = spawnSync("bash", ["-e", "-c", script], {
          env: {
            ...process.env,
            COVERAGE_SPLIT: split,
            ...passed,
            [dependency]: fixture.result,
          },
        });
        const required =
          split === "true" || dependency === "BUILD_RESULT" || dependency === "SHARD_RESULT";
        const expected = required ? fixture.exit : 0;
        assert.equal(child.status, expected, `split=${split}, ${dependency}: ${fixture.result}`);
      }
    }
  }
});

test("Benchmarks enforces change detection and any required benchmark jobs", () => {
  const script = workflowJob(benchmarkWorkflow, "benchmark-gate")
    .split("        run: |\n")[1]
    .replace(/^          /gm, "");
  const passed = { CHANGE_RESULT: "success", BUILD_RESULT: "success", SHARD_RESULT: "success" };
  for (const required of ["true", "false"]) {
    for (const dependency of Object.keys(passed)) {
      for (const fixture of results) {
        const child = spawnSync("bash", ["-eu", "-c", script], {
          env: {
            ...process.env,
            BENCHMARKS_CHANGED: required,
            ...passed,
            [dependency]: fixture.result,
          },
        });
        const expected = required === "true" || dependency === "CHANGE_RESULT" ? fixture.exit : 0;
        assert.equal(
          child.status,
          expected,
          `required=${required}, ${dependency}: ${fixture.result}`,
        );
      }
    }
  }
});

for (const name of ["quality", "tests-gate"]) {
  test(`${name} cannot pass when a dependency fails, cancels, or skips`, () => {
    const body = job(name);
    assert.ok(body);
    assert.ok(
      body.includes(
        "\n    if: ${{ !(github.event_name == 'push' && github.ref == 'refs/heads/main') && !cancelled() }}\n",
      ),
    );
    const needs = body
      .match(/needs:\s*\[([^\]]+)\]/)[1]
      .split(",")
      .map((value) => value.trim())
      .filter(Boolean);
    const [command, args] = workflowGateCommand(body);
    for (const dependency of needs) {
      for (const fixture of results) {
        const input = Object.fromEntries(needs.map((id) => [id, { result: "success" }]));
        input[dependency].result = fixture.result;
        const child = spawnSync(command, args, {
          encoding: "utf8",
          env: {
            ...process.env,
            MACOS_REQUIRED: "",
            MACOS_EVENT:
              dependency === "tests"
                ? "pull_request"
                : dependency.startsWith("rust-tests-merge-group")
                  ? "merge_group"
                  : "push",
            RESULTS: JSON.stringify(input),
          },
        });
        assert.equal(
          child.status,
          fixture.exit,
          `${name}/${dependency}/${fixture.result}: ${child.stderr}`,
        );
      }
    }
  });
}

test("required names and every full test family remain in the aggregate", () => {
  assert.match(job("tests-gate"), /name: Tests with coverage\n/);
  assert.match(job("ast-analysis"), /name: AST analysis\n/);
  const needs = readWorkflow(path.join(root, ".github/workflows/ci.yml")).jobs["tests-gate"].needs;
  for (const name of [
    "quality",
    "packages",
    "javascript-coverage",
    "linux-api-tests",
    "native-test-build",
    "native-rust-tests",
    "native-rust-tests-macos",
    "native-api-tests",
    "native-api-tests-macos",
    "tests",
    "crate-tests",
    "napi-tests",
    "timeout-policy-browser-tests",
  ])
    assert.ok(needs.includes(name), name);
  for (const name of [
    "rust-coverage-build",
    "rust-coverage-build-integration",
    "rust-coverage-shards",
    "rust-coverage-shards-integration",
    "native-test-build",
    "native-rust-tests",
    "native-rust-tests-macos",
    "native-api-tests",
    "native-api-tests-macos",
  ])
    assert.doesNotMatch(job(name), /docs-only.*!= 'true'/);
});

test("docs-only-scope excludes AGENTS.md, CLAUDE.md, and full-test paths", () => {
  assert.equal(isDocsOnlyPath("README.md"), true);
  assert.equal(isDocsOnlyPath("docs/why.md"), true);
  assert.equal(isDocsOnlyPath("AGENTS.md"), false);
  assert.equal(isDocsOnlyPath(".github/AGENTS.md"), false);
  assert.equal(isDocsOnlyPath("CLAUDE.md"), false);
  assert.equal(isDocsOnlyPath(".github/CLAUDE.md"), false);
  assert.equal(isDocsOnlyPath("docs/cli/tests-audit.md"), false);
  assert.equal(isDocsOnlyPath("packages/no-mistakes/README.md"), false);
  assert.equal(isDocsOnlyPath("crates/no-mistakes/src/lib.rs"), false);
  assert.equal(docsOnly([{ status: "M", path: "README.md" }]), true);
  assert.equal(docsOnly([{ status: "M", path: "AGENTS.md" }]), false);
});

test("docs-only pull requests skip Linux runtime, JavaScript shards, and package checks while keeping required gates green", () => {
  const ci = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  for (const id of ["linux-runtime", "javascript-shards", "javascript-coverage", "packages"]) {
    const entry = ci.jobs[id];
    assert.ok([entry.needs].flat().includes("changes"), `${id} needs changes`);
    assert.match(entry.if, /needs\.changes\.outputs\.docs-only != 'true'/, id);
  }
  const ast = ci.jobs["ast-analysis"];
  assert.deepEqual(ast.needs, ["changes", "linux-runtime"]);
  assert.match(
    ast.if,
    /needs\.linux-runtime\.result == 'skipped' && needs\.changes\.outputs\.docs-only == 'true'/,
  );

  const gate = ci.jobs["tests-gate"];
  const gateStep = gate.steps.find((step) => step.name === "Require all component jobs");
  assert.equal(gateStep.env.DOCS_ONLY, "${{ needs.changes.outputs.docs-only }}");

  const docsOnlySkipped = [
    "packages",
    "javascript-shards",
    "javascript-coverage",
    "linux-api-tests",
  ];
  const allSuccess = Object.fromEntries(gate.needs.map((id) => [id, { result: "success" }]));
  const docsOnlyResults = { ...allSuccess };
  for (const id of docsOnlySkipped) docsOnlyResults[id] = { result: "skipped" };
  const script = path.join(import.meta.dirname, "tests-gate.mts");

  const allowed = spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env: {
      ...process.env,
      RESULTS: JSON.stringify(docsOnlyResults),
      MACOS_EVENT: "pull_request",
      DOCS_ONLY: "true",
      PATCH_REQUIRED: "true",
    },
  });
  assert.equal(allowed.status, 0, allowed.stderr);

  const nonDocsPr = spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env: {
      ...process.env,
      RESULTS: JSON.stringify(docsOnlyResults),
      MACOS_EVENT: "pull_request",
      DOCS_ONLY: "false",
      PATCH_REQUIRED: "true",
    },
  });
  assert.notEqual(nonDocsPr.status, 0);

  const mergeGroup = spawnSync(process.execPath, [script], {
    encoding: "utf8",
    env: {
      ...process.env,
      RESULTS: JSON.stringify({
        ...allSuccess,
        "javascript-shards": { result: "skipped" },
        "linux-api-tests": { result: "skipped" },
      }),
      MACOS_EVENT: "merge_group",
      DOCS_ONLY: "true",
      PATCH_REQUIRED: "false",
    },
  });
  assert.notEqual(mergeGroup.status, 0);
});

test("JavaScript shards merge LCOV with the same Vitest configuration", () => {
  const shards = job("javascript-shards");
  assert.match(shards, /shard: \[1, 2\]/);
  assert.match(shards, /--shard=\$\{\{ matrix\.shard \}\}\/2/);
  assert.match(shards, /reporter=blob/);
  assert.match(job("quality-links"), /name: Documentation links/);
  assert.match(job("javascript-shards"), /runs-on: ubuntu-latest/);
  assert.match(job("javascript-shards"), /include-hidden-files: true/);
  assert.match(job("javascript-shards"), /path: \.vitest\/blob/);
  assert.match(job("javascript-coverage"), /path: \.vitest\/blob/);
  assert.match(job("javascript-coverage"), /vitest --merge-reports --coverage/);
  assert.doesNotMatch(job("javascript-coverage"), /vitest-shard.config/);
  assert.match(job("javascript-coverage"), /needs.javascript-shards.result/);
});

test("documentation tests cannot delay coverage archive consumers", () => {
  assert.match(job("docs-tests"), /bash \.github\/scripts\/rust-validation\.sh doc/);
  assert.match(job("docs-tests"), /shared-key: rust-doctests-v1/);
  assert.doesNotMatch(job("rust-coverage-build"), /rust-validation\.sh doc/);
  assert.doesNotMatch(job("rust-coverage-shards"), /needs:.*docs-tests/);
  assert.match(job("tests-gate"), /docs-tests/);
});

test("native workspace caches preserve content-verified compiler inputs as one artifact", () => {
  for (const id of ["native-api-tests", "native-api-tests-macos"]) {
    const body = job(id);
    assert.match(body, /shared-key: cargo-registry-v1/);
    assert.match(body, /cache-targets: false/);
    assert.ok(body.includes("id: native-workspace-cache"));
    assert.match(body, /uses: actions\/cache\/restore@[a-f0-9]{40}/);
    assert.match(body, /crates\/\*\*\/\*\.rs/);
    assert.match(body, /target\/debug/);
    assert.match(body, /runner\.temp \}\}\/nm-cargo-inputs/);
    const key = body.match(/^          key: ([^\n]+)/m)[1];
    const fallback = body.match(/restore-keys: \|\n            ([^\n]+)/)[1];
    assert.equal(key, fallback + "${{ hashFiles('crates/**/*.rs') }}");
    assert.ok(fallback.includes("steps.native-rust-toolchain.outputs.cachekey"));
    assert.ok(fallback.includes("env.RUSTFLAGS"));
    assert.ok(fallback.includes("hashFiles('Cargo.toml'"));
    const restore = body.indexOf("cargo-cache-inputs.mts restore");
    const compile = body.indexOf("node .github/scripts/build-native.mts");
    const capture = body.indexOf("cargo-cache-inputs.mts capture");
    assert.ok(restore > 0 && restore < compile && compile < capture);
    assert.match(body, /steps\.native-workspace-cache\.outputs\.cache-hit/);
  }
});

test("Linux CLI and addon producers preserve their commands and publish separate artifacts", () => {
  const body = job("linux-runtime");
  assert.match(body, /fail-fast: false/);
  assert.match(body, /role: cli\s+binary: target\/debug\/no-mistakes\s/);
  assert.match(body, /role: addon\s+binary: target\/debug\/no-mistakes\.node\s/);
  const step = (name) => body.split(`- name: ${name}\n`)[1]?.split(/\n      - name:/)[0];
  const cli = step("Build Linux CLI");
  const addon = step("Build Linux N-API addon");
  assert.match(
    cli,
    /if: \$\{\{ \(matrix.role == 'cli'\) && steps.build-artifact-source.outputs.reuse != 'true' \}\}/,
  );
  assert.match(
    cli,
    /run: cargo build --locked -p no-mistakes --bin no-mistakes --config \.github\/ci-analysis-cli\.toml\s*$/,
  );
  assert.match(
    addon,
    /if: \$\{\{ \(matrix.role == 'addon'\) && steps.build-artifact-source.outputs.reuse != 'true' \}\}/,
  );
  assert.match(
    addon,
    /cargo build --locked -p no-mistakes-napi\s+cp target\/debug\/libno_mistakes_napi\.so target\/debug\/no-mistakes\.node/,
  );
  assert.doesNotMatch(body, /NO_MISTAKES_BUILD_NAPI/);
  assert.doesNotMatch(body, /--all-features|--no-default-features|--release|crate-type =/);
  assert.match(body, /name: linux-runtime-\$\{\{ matrix.role \}\}/);
  assert.match(body, /path: \$\{\{ matrix.binary \}\}/);
  assert.equal([...body.matchAll(/uses: actions\/upload-artifact@/g)].length, 1);
  assert.match(job("linux-api-tests"), /needs: \[changes, linux-runtime\]/);
});

test("Linux role caches restore content sidecars after shared dependencies and before compilation", () => {
  const body = job("linux-runtime");
  const dependency = body.indexOf("shared-key: linux-runtime-v1");
  const workspace = body.indexOf("id: linux-workspace-cache");
  const restore = body.indexOf("cargo-cache-inputs.mts restore");
  const cli = body.indexOf("- name: Build Linux CLI");
  const addon = body.indexOf("- name: Build Linux N-API addon");
  const capture = body.indexOf("cargo-cache-inputs.mts capture");
  assert.ok(
    dependency < workspace &&
      workspace < restore &&
      restore < cli &&
      cli < addon &&
      addon < capture,
  );
  assert.match(body, /cache-workspace-crates: false/);
  assert.match(body, /cache-on-failure: false/);
  assert.match(body, /workspaces: \. -> target/);
  assert.match(
    body,
    /target\/debug\s+target\/\.rustc_info\.json\s+\$\{\{ runner.temp \}\}\/linux-cargo-inputs/,
  );
  const key = body.match(/^          key: ([^\n]+)/m)[1];
  const fallback = body.match(/restore-keys: \|\n            ([^\n]+)/)[1];
  assert.equal(key, fallback + "${{ hashFiles('crates/**/*.rs') }}");
  assert.match(
    body,
    /CLI_PROFILE_PREFIX: \$\{\{ matrix.role == 'cli' && format\('\{0\}-', hashFiles\('\.github\/ci-analysis-cli\.toml'\)\) \|\| '' \}\}/,
  );
  for (const part of [
    "matrix.role",
    "steps.linux-rust-toolchain.outputs.cachekey",
    "env.RUSTFLAGS",
    "env.CLI_PROFILE_PREFIX",
    "'Cargo.toml'",
    "'Cargo.lock'",
    "'crates/**/Cargo.toml'",
  ])
    assert.ok(fallback.includes(part), `Linux cache prefix must retain ${part}`);
});

test("timeout-policy-browser-tests gates on its computed path scope and tests-gate wires TIMEOUT_POLICY_BROWSER_REQUIRED", () => {
  const ci = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  const browser = ci.jobs["timeout-policy-browser-tests"];
  assert.ok(browser);
  assert.deepEqual([browser.needs].flat(), ["changes"]);
  assert.equal(
    browser.if,
    "${{ !(github.event_name == 'push' && github.ref == 'refs/heads/main') && needs.changes.outputs.timeout-policy-browser == 'true' }}",
  );
  const gate = ci.jobs["tests-gate"];
  assert.ok(gate.needs.includes("timeout-policy-browser-tests"));
  const gateStep = gate.steps.find((step) => step.name === "Require all component jobs");
  assert.ok(gateStep);
  assert.equal(
    gateStep.env.TIMEOUT_POLICY_BROWSER_REQUIRED,
    "${{ needs.changes.outputs.timeout-policy-browser }}",
  );
  const cli = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "timeout-policy-browser-scope.mts"), "--all"],
    { encoding: "utf8" },
  );
  assert.equal(cli.status, 0, cli.stderr);
  assert.equal(cli.stdout, "changed=true\n");
});

test("a popup destination change alone selects the Chromium job", () => {
  const cli = spawnSync(
    process.execPath,
    [path.join(import.meta.dirname, "timeout-policy-browser-scope.mts")],
    {
      input: "M\0fixtures/playwright-popup/orders.html\0",
      encoding: "utf8",
    },
  );
  assert.equal(cli.status, 0, cli.stderr);
  assert.equal(cli.stdout, "changed=true\n");
});

test("internal Rust PRs skip JS consumers but still require patch coverage", () => {
  const { jobs } = readWorkflow(path.join(root, ".github/workflows/ci.yml"));
  assert.match(jobs.changes.outputs["internal-rust"], /github.event_name == 'pull_request'/);
  const results = { changes: { result: "success", outputs: { "internal-rust": "true" } } };
  for (const id of [
    "javascript-shards",
    "javascript-coverage",
    "linux-api-tests",
    "shadow-test-plan",
  ]) {
    assert.match(jobs[id].if, /internal-rust != 'true'/);
    if (id !== "shadow-test-plan") results[id] = { result: "skipped" };
  }
  assert.doesNotMatch(jobs["linux-runtime"].if, /internal-rust/);
  const gate = (result) =>
    spawnSync(process.execPath, [path.join(import.meta.dirname, "tests-gate.mts")], {
      env: {
        MACOS_EVENT: "pull_request",
        RESULTS: JSON.stringify({ ...results, tests: { result } }),
      },
    }).status;
  assert.equal(gate("success"), 0);
  assert.equal(gate("skipped"), 1);
  assert.doesNotMatch(jobs.packages.if, /internal-rust/);
  const step = (name) => jobs.packages.steps.find((step) => step.name === name);
  assert.equal(step("Check Cargo packages").if, "${{ needs.changes.outputs.rust == 'true' }}");
  assert.match(step("Check npm packages").if, /internal-rust != 'true'/);
  results.packages = { result: "skipped" };
  assert.equal(gate("success"), 1);
  results.packages.result = "success";
  results["linux-api-tests"].result = "failure";
  assert.equal(gate("success"), 1);
});
