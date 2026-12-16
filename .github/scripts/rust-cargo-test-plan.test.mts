import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import {
  buildCargoFilterPlan,
  main,
  parseTargetClause,
  resolveChangedFiles,
  runCargoTestPlan,
} from "./rust-cargo-test-plan.mts";

const SHA_BASE = "1".repeat(40);
const SHA_HEAD = "2".repeat(40);

test("parseTargetClause parses lib, test, bin, and invalid runner_args", () => {
  assert.deepEqual(
    parseTargetClause({
      runner_args: [
        "--manifest-path",
        "Cargo.toml",
        "-p",
        "no-mistakes",
        "--lib",
        "-E",
        "test(/^alpha::/)",
      ],
    }),
    { kind: "lib", expr: "test(/^alpha::/)" },
  );
  assert.deepEqual(
    parseTargetClause({
      runner_args: ["-p", "no-mistakes", "--test", "suite_cli_queries", "-E", "test(/^sub::/)"],
    }),
    {
      kind: "integration",
      clause: "(binary_id(=no-mistakes::suite_cli_queries) & (test(/^sub::/)))",
    },
  );
  assert.deepEqual(
    parseTargetClause({ runner_args: ["-p", "no-mistakes", "--test", "suite_contracts"] }),
    { kind: "integration", clause: "binary_id(=no-mistakes::suite_contracts)" },
  );
  assert.deepEqual(
    parseTargetClause({
      runner_args: ["-p", "no-mistakes", "--bin", "no-mistakes", "-E", "test(/^diag::/)"],
    }),
    {
      kind: "integration",
      clause: "(binary_id(=no-mistakes::bin/no-mistakes) & (test(/^diag::/)))",
    },
  );
  assert.deepEqual(
    parseTargetClause({ runner_args: ["-p", "no-mistakes", "--bin", "no-mistakes"] }),
    { kind: "integration", clause: "binary_id(=no-mistakes::bin/no-mistakes)" },
  );
  assert.deepEqual(parseTargetClause(null), { kind: "unknown" });
  assert.deepEqual(parseTargetClause({ runner_args: ["--lib", "-E"] }), { kind: "unknown" });
  assert.deepEqual(parseTargetClause({ runner_args: ["--test", "bad/name"] }), { kind: "unknown" });
  assert.deepEqual(parseTargetClause({ runner_args: ["--bin", "../bad"] }), { kind: "unknown" });
  assert.deepEqual(parseTargetClause({ runner_args: ["--example", "demo"] }), { kind: "unknown" });
});

test("a CLI binary hit keeps integration suites that launch it as a subprocess", () => {
  const file = new URL("./fixtures/rust-cargo-test-plan/subprocess.json", import.meta.url);
  const plan = buildCargoFilterPlan(JSON.parse(readFileSync(file, "utf8")));
  assert.equal(plan.integrationFilter, "");
  assert.equal(plan.libFilter, "!package(=no-mistakes)");
  assert.equal(plan.fallbackReason, "integration-unresolved");
});

test("buildCargoFilterPlan narrows lib and integration filters while preserving sibling crates", () => {
  const plan = buildCargoFilterPlan({
    fallback_triggered: false,
    unaccounted_changed_files: [],
    warnings: [{ type: "cargo-target-unresolved", file: "crates/other/src/lib.rs" }],
    execution_targets: [
      { runner: "cargo", project: "no-mistakes-napi", runner_args: ["--lib"] },
      { runner: "cargo", project: "no-mistakes", runner_args: ["--lib", "-E", "test(/^a::/)"] },
      { runner: "cargo", project: "no-mistakes", runner_args: ["--lib", "-E", "test(/^b::/)"] },
      {
        runner: "cargo",
        project: "no-mistakes",
        runner_args: ["--test", "suite_cli_queries", "-E", "test(/^cli_/)"],
      },
    ],
  });
  assert.equal(plan.active, true);
  assert.equal(
    plan.libFilter,
    "!package(=no-mistakes) | (binary_id(=no-mistakes) & ((test(/^a::/)) | (test(/^b::/))))",
  );
  assert.equal(
    plan.integrationFilter,
    "!package(=no-mistakes) | (binary_id(=no-mistakes::suite_cli_queries) & (test(/^cli_/)))",
  );
  assert.equal(plan.fallbackReason, "");

  const single = buildCargoFilterPlan({
    fallback_triggered: false,
    execution_targets: [
      { runner: "cargo", project: "no-mistakes", runner_args: ["--lib", "-E", "test(/^only::/)"] },
    ],
  });
  assert.equal(
    single.libFilter,
    "!package(=no-mistakes) | (binary_id(=no-mistakes) & (test(/^only::/)))",
  );
  assert.equal(single.integrationFilter, "!package(=no-mistakes)");

  const none = buildCargoFilterPlan({ fallback_triggered: false, execution_targets: [] });
  assert.deepEqual(none, {
    active: true,
    libFilter: "!package(=no-mistakes)",
    integrationFilter: "!package(=no-mistakes)",
    fallbackReason: "",
  });
});

test("buildCargoFilterPlan fails closed on fallbacks, unresolved ownership, unknown targets, and length limit", () => {
  assert.deepEqual(buildCargoFilterPlan(null), {
    active: false,
    libFilter: "",
    integrationFilter: "",
    fallbackReason: "invalid-plan",
  });
  assert.deepEqual(
    buildCargoFilterPlan({ fallback_triggered: true, fallback_reason: "Cargo.toml\nchanged" }),
    { active: false, libFilter: "", integrationFilter: "", fallbackReason: "Cargo.toml changed" },
  );
  assert.deepEqual(
    buildCargoFilterPlan({ fallback_triggered: false, unaccounted_changed_files: ["x.rs"] }),
    {
      active: false,
      libFilter: "",
      integrationFilter: "",
      fallbackReason: "unaccounted-rust-inputs",
    },
  );

  const srcUnresolved = buildCargoFilterPlan({
    fallback_triggered: false,
    warnings: [
      { type: "cargo-target-unresolved", file: "crates/no-mistakes/src/check_discovery/tests.rs" },
    ],
    execution_targets: [
      { runner: "cargo", project: "no-mistakes", runner_args: ["--test", "suite_contracts"] },
    ],
  });
  assert.equal(srcUnresolved.active, true);
  assert.equal(srcUnresolved.libFilter, "");
  assert.equal(
    srcUnresolved.integrationFilter,
    "!package(=no-mistakes) | binary_id(=no-mistakes::suite_contracts)",
  );
  assert.equal(srcUnresolved.fallbackReason, "lib-unresolved");

  const testsUnresolved = buildCargoFilterPlan({
    fallback_triggered: false,
    warnings: [{ type: "cargo-target-unresolved", file: "crates/no-mistakes/tests/common/mod.rs" }],
    execution_targets: [
      { runner: "cargo", project: "no-mistakes", runner_args: ["--lib", "-E", "test(/^m::/)"] },
    ],
  });
  assert.equal(
    testsUnresolved.libFilter,
    "!package(=no-mistakes) | (binary_id(=no-mistakes) & (test(/^m::/)))",
  );
  assert.equal(testsUnresolved.integrationFilter, "");
  assert.equal(testsUnresolved.fallbackReason, "integration-unresolved");

  const mainUnresolved = buildCargoFilterPlan({
    fallback_triggered: false,
    warnings: [{ type: "cargo-target-unresolved", file: "crates/no-mistakes/src/main/helpers.rs" }],
    execution_targets: [],
  });
  assert.deepEqual(mainUnresolved, {
    active: false,
    libFilter: "",
    integrationFilter: "",
    fallbackReason: "lib-unresolved,integration-unresolved",
  });

  const unfilteredLibTarget = buildCargoFilterPlan({
    fallback_triggered: false,
    execution_targets: [{ runner: "cargo", project: "no-mistakes", runner_args: ["--lib"] }],
  });
  assert.equal(unfilteredLibTarget.libFilter, "");
  assert.equal(unfilteredLibTarget.integrationFilter, "!package(=no-mistakes)");

  const unknownTarget = buildCargoFilterPlan({
    fallback_triggered: false,
    execution_targets: [{ runner: "cargo", project: "no-mistakes", runner_args: ["--bench", "x"] }],
  });
  assert.equal(unknownTarget.active, false);

  const oversized = buildCargoFilterPlan(
    {
      fallback_triggered: false,
      execution_targets: [
        {
          runner: "cargo",
          project: "no-mistakes",
          runner_args: ["--lib", "-E", "test(/^very_long_expr::/)"],
        },
        { runner: "cargo", project: "no-mistakes", runner_args: ["--test", "suite_cli_queries"] },
      ],
    },
    { maxFilterLength: 30 },
  );
  assert.deepEqual(oversized, {
    active: false,
    libFilter: "",
    integrationFilter: "",
    fallbackReason: "lib-filter-too-long,integration-filter-too-long",
  });
});

test("resolveChangedFiles fetches missing commits/merge-base and filters to Rust inputs", () => {
  assert.deepEqual(
    resolveChangedFiles({ event: "pull_request", baseSha: "0".repeat(40), headSha: SHA_HEAD }),
    {
      ok: false,
      reason: "missing-diff-range",
      files: [],
    },
  );

  const calls = [];
  const seen = new Set();
  let mergeAttempts = 0;
  const okRes = resolveChangedFiles({
    event: "pull_request",
    baseSha: SHA_BASE,
    headSha: SHA_HEAD,
    resolveBase: () => SHA_BASE,
    runGit: (args) => {
      calls.push(args);
      if (args[0] === "cat-file") {
        const sha = args[2].slice(0, 40);
        return { status: seen.has(sha) ? 0 : 1 };
      }
      if (args[0] === "fetch" && args[3] !== "--deepen=300") {
        seen.add(args[4]);
        return { status: 0 };
      }
      if (args[0] === "merge-base") {
        mergeAttempts += 1;
        return { status: mergeAttempts >= 2 ? 0 : 1 };
      }
      if (args[0] === "fetch" && args[2] === "--deepen=300") return { status: 0 };
      if (args[0] === "diff") {
        return {
          status: 0,
          stdout:
            "README.md\0crates/no-mistakes/src/lib.rs\0.github/scripts/rust-coverage-shards.mts\0",
        };
      }
      return { status: 1 };
    },
  });
  assert.equal(okRes.ok, true);
  assert.deepEqual(okRes.files, [
    "crates/no-mistakes/src/lib.rs",
    ".github/scripts/rust-coverage-shards.mts",
  ]);
  assert.ok(calls.some((args) => args.includes("--deepen=300")));

  assert.equal(
    resolveChangedFiles({
      event: "pull_request",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      runGit: (args) =>
        args[0] === "cat-file" || args[0] === "fetch" ? { status: 1 } : { status: 0 },
    }).reason,
    "missing-diff-range",
  );
  assert.equal(
    resolveChangedFiles({
      event: "pull_request",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      runGit: (args) => (args[0] === "merge-base" ? { status: 1 } : { status: 0 }),
    }).reason,
    "missing-diff-range",
  );
  assert.equal(
    resolveChangedFiles({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => {
        throw new Error("bad base");
      },
      runGit: () => ({ status: 0 }),
    }).reason,
    "missing-diff-range",
  );
  assert.equal(
    resolveChangedFiles({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => SHA_BASE,
      runGit: (args) => (args[0] === "diff" ? { status: 1 } : { status: 0 }),
    }).reason,
    "git-diff-failed",
  );
  assert.equal(
    resolveChangedFiles({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => SHA_BASE,
      runGit: (args) => (args[0] === "diff" ? { status: 0, stdout: "README.md\0" } : { status: 0 }),
    }).reason,
    "no-rust-inputs",
  );
});

test("runCargoTestPlan enforces event gate, passes changed-files, and fails closed on errors", () => {
  for (const event of ["push", "workflow_dispatch"]) {
    const res = runCargoTestPlan({ event, baseSha: SHA_BASE, headSha: SHA_HEAD });
    assert.deepEqual(res, {
      active: false,
      libFilter: "",
      integrationFilter: "",
      fallbackReason: "event-unfiltered",
    });
  }

  let capturedList = "";
  const ok = runCargoTestPlan({
    event: "merge_group",
    baseSha: SHA_BASE,
    headSha: SHA_HEAD,
    root: "/repo",
    resolveBase: () => SHA_BASE,
    runGit: (args) =>
      args[0] === "diff" ? { status: 0, stdout: "crates/no-mistakes/src/lib.rs\0" } : { status: 0 },
    runPlanner: (cli, args) => {
      assert.equal(cli, "target/debug/no-mistakes");
      capturedList = readFileSync(args[args.indexOf("--changed-files") + 1], "utf8");
      return {
        status: 0,
        stdout: JSON.stringify({
          fallback_triggered: false,
          execution_targets: [
            {
              runner: "cargo",
              project: "no-mistakes",
              runner_args: ["--lib", "-E", "test(/^x::/)"],
            },
          ],
        }),
      };
    },
  });
  assert.equal(capturedList, "crates/no-mistakes/src/lib.rs\n");
  assert.equal(ok.active, true);

  assert.equal(
    runCargoTestPlan({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => SHA_BASE,
      runGit: (args) =>
        args[0] === "diff"
          ? { status: 0, stdout: "crates/no-mistakes/src/lib.rs\0" }
          : { status: 0 },
      runPlanner: () => ({ status: 1, stdout: "" }),
    }).fallbackReason,
    "planner-error",
  );

  assert.equal(
    runCargoTestPlan({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => SHA_BASE,
      runGit: (args) =>
        args[0] === "diff"
          ? { status: 0, stdout: "crates/no-mistakes/src/lib.rs\0" }
          : { status: 0 },
      runPlanner: () => ({ status: 0, stdout: "not json" }),
    }).fallbackReason,
    "planner-error",
  );
});

test("main writes GITHUB_OUTPUT keys and handles real git CLI invocation", () => {
  const dir = mkdtempSync(join(tmpdir(), "rust-cargo-plan-cli-"));
  try {
    const outFile = join(dir, "github-output.txt");
    const code = main(
      ["--event", "push", "--base", SHA_BASE, "--head", SHA_HEAD, "--github-output", outFile],
      (opts) => {
        assert.equal(opts.event, "push");
        return {
          active: false,
          libFilter: "",
          integrationFilter: "",
          fallbackReason: "event-unfiltered",
        };
      },
    );
    assert.equal(code, 0);
    assert.equal(
      readFileSync(outFile, "utf8"),
      "active=false\nlib-filter=\nintegration-filter=\nfallback-reason=event-unfiltered\n",
    );
    assert.throws(() => main(["--bogus"]), /Invalid CLI argument/);

    const repo = join(dir, "repo");
    const run = (args, cwd = repo) => {
      const res = spawnSync("git", args, { cwd, encoding: "utf8" });
      assert.equal(res.status, 0, res.stderr);
      return res.stdout.trim();
    };
    mkdirSync(repo, { recursive: true });
    run(["init", "--quiet"]);
    run(["config", "user.email", "ci@example.com"]);
    run(["config", "user.name", "CI"]);
    writeFileSync(join(repo, "README.md"), "init\n");
    run(["add", "README.md"]);
    run(["commit", "--quiet", "-m", "init"]);
    const base = run(["rev-parse", "HEAD"]);
    writeFileSync(join(repo, "README.md"), "doc update\n");
    run(["add", "README.md"]);
    run(["commit", "--quiet", "-m", "docs"]);
    const head = run(["rev-parse", "HEAD"]);
    const cliOut = join(dir, "cli-out.txt");
    const script = resolve(import.meta.dirname, "rust-cargo-test-plan.mts");
    const exec = spawnSync(
      process.execPath,
      [
        script,
        "--event",
        "pull_request",
        "--base",
        base,
        "--head",
        head,
        "--root",
        repo,
        "--github-output",
        cliOut,
      ],
      { cwd: repo, encoding: "utf8" },
    );
    assert.equal(exec.status, 0, exec.stderr);
    assert.match(readFileSync(cliOut, "utf8"), /fallback-reason=no-rust-inputs/);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("planner failures report the cause and keep both suites unfiltered", () => {
  for (const [result, cause] of [
    [{ status: 1, stderr: "invalid\nmanifest" }, "invalid manifest"],
    [{ status: null, error: new Error("spawn ENOENT") }, "spawn ENOENT"],
  ]) {
    const diagnostics = [];
    const plan = runCargoTestPlan({
      event: "merge_group",
      baseSha: SHA_BASE,
      headSha: SHA_HEAD,
      resolveBase: () => SHA_BASE,
      runGit: (args) =>
        args[0] === "diff"
          ? { status: 0, stdout: "crates/no-mistakes/src/lib.rs\0" }
          : { status: 0 },
      runPlanner: () => result,
      reportFailure: (message) => diagnostics.push(message),
    });
    assert.deepEqual(diagnostics, [`Cargo planner failed, running the full suite: ${cause}`]);
    assert.deepEqual(plan, {
      active: false,
      libFilter: "",
      integrationFilter: "",
      fallbackReason: "planner-error",
    });
  }
});

test("bundled Cargo runner documentation matches the public execution target", () => {
  const types = readFileSync("packages/no-mistakes/test-types.d.ts", "utf8");
  const docs = readFileSync(
    "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/tests-plan.md",
    "utf8",
  );
  assert.match(types, /interface TestExecutionTarget \{[^}]*runner: TestPlanFramework;/);
  assert.match(types, /type TestPlanFramework =[^;]*"cargo"/);
  assert.match(docs, /Each Cargo `TestExecutionTarget` has `runner: "cargo"`/);
});
