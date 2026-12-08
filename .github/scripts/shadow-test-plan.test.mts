import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import {
  discoverVitestFiles,
  globToRegExp,
  parseCliArgs,
  parseTimings,
  renderMarkdown,
  runShadowPlan,
} from "./shadow-test-plan.mts";
import { readWorkflow } from "./workflow-contract.mts";

const repoRoot = path.resolve(import.meta.dirname, "../..");

function createTempRepo(t) {
  const dir = mkdtempSync(path.join(tmpdir(), "shadow-test-plan-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  mkdirSync(path.join(dir, "packages/pkg-a/scripts"), { recursive: true });
  mkdirSync(path.join(dir, "tests/js/nested"), { recursive: true });
  writeFileSync(
    path.join(dir, "vitest.config.js"),
    [
      'const { defineConfig } = require("vitest/config");',
      "module.exports = defineConfig({",
      "  test: {",
      '    include: ["packages/*/scripts/*.test.js", "tests/js/**/*.test.js"],',
      '    exclude: ["tests/js/ignored.test.js"],',
      "  },",
      "});",
      "",
    ].join("\n"),
  );
  writeFileSync(path.join(dir, "packages/pkg-a/scripts/a.test.js"), "");
  writeFileSync(path.join(dir, "tests/js/top.test.js"), "");
  writeFileSync(path.join(dir, "tests/js/nested/deep.test.js"), "");
  writeFileSync(path.join(dir, "tests/js/ignored.test.js"), "");
  writeFileSync(path.join(dir, "tests/js/helper.js"), "");
  return dir;
}

test("parseTimings extracts phase timings and ignores unrelated stderr lines", () => {
  const timings = parseTimings(
    [
      "Warning: unresolved config fallback",
      "[timing] prepare: 123.450ms",
      "[timing] select.vitest: 9.200ms",
      "[timing] total: 132.650ms",
    ].join("\n"),
  );
  assert.deepEqual(timings, { prepare: 123.45, "select.vitest": 9.2, total: 132.65 });
});

test("globToRegExp and discoverVitestFiles evaluate vitest.config.js without node_modules", (t) => {
  const dir = createTempRepo(t);
  assert.equal(globToRegExp("tests/js/**/*.test.js").test("tests/js/top.test.js"), true);
  assert.equal(globToRegExp("tests/js/**/*.test.js").test("tests/js/nested/deep.test.js"), true);
  assert.equal(globToRegExp("tests/js/**/*.test.js").test("tests/js/helper.js"), false);
  assert.equal(globToRegExp("packages/**").test("packages/pkg-a/scripts/a.test.js"), true);
  assert.equal(globToRegExp("tests/js/???.test.js").test("tests/js/top.test.js"), true);
  assert.equal(globToRegExp("tests/js/???.test.js").test("tests/js/helper.js"), false);
  assert.equal(globToRegExp("tests/js/*.{js,mjs}").test("tests/js/helper.js"), true);
  assert.equal(globToRegExp("tests/js/*.{js,mjs}").test("tests/js/helper.ts"), false);
  assert.equal(globToRegExp("tests/js/open{file.js").test("tests/js/open{file.js"), true);
  assert.deepEqual(discoverVitestFiles(dir), {
    status: "ok",
    files: [
      "packages/pkg-a/scripts/a.test.js",
      "tests/js/nested/deep.test.js",
      "tests/js/top.test.js",
    ],
    configMissing: false,
    unrecognizedInclude: false,
    reason: null,
  });

  const missingDir = mkdtempSync(path.join(tmpdir(), "shadow-missing-cfg-"));
  t.after(() => rmSync(missingDir, { recursive: true, force: true }));
  assert.deepEqual(discoverVitestFiles(missingDir), {
    status: "could-not-analyse",
    files: [],
    configMissing: true,
    unrecognizedInclude: false,
    reason: "vitest.config.js not found",
  });

  writeFileSync(path.join(missingDir, "shared.cjs"), 'module.exports = ["spec/*.test.js"];\n');
  mkdirSync(path.join(missingDir, "spec"), { recursive: true });
  writeFileSync(path.join(missingDir, "spec/one.test.js"), "");
  writeFileSync(
    path.join(missingDir, "vitest.config.js"),
    'module.exports = { default: { test: { include: require("./shared.cjs") } } };\n',
  );
  assert.deepEqual(discoverVitestFiles(missingDir), {
    status: "ok",
    files: ["spec/one.test.js"],
    configMissing: false,
    unrecognizedInclude: false,
    reason: null,
  });
});

test("discoverVitestFiles and runShadowPlan report could-not-analyse for unreadable or empty Vitest inventory", (t) => {
  const brokenDir = mkdtempSync(path.join(tmpdir(), "shadow-broken-cfg-"));
  t.after(() => rmSync(brokenDir, { recursive: true, force: true }));
  writeFileSync(path.join(brokenDir, "vitest.config.js"), 'throw new Error("boom");\n');
  const loadErr = discoverVitestFiles(brokenDir);
  assert.equal(loadErr.status, "could-not-analyse");
  assert.equal(loadErr.configMissing, false);
  assert.equal(loadErr.unrecognizedInclude, true);
  assert.match(loadErr.reason, /^failed to load vitest\.config\.js: boom/);

  for (const [label, cfg] of [
    ["non-array include", 'module.exports = { test: { include: "*.test.js" } };\n'],
    ["empty include", "module.exports = { test: { include: [] } };\n"],
    ["non-string include item", "module.exports = { test: { include: [123] } };\n"],
  ]) {
    writeFileSync(path.join(brokenDir, "vitest.config.js"), cfg);
    const badInclude = discoverVitestFiles(brokenDir);
    assert.equal(badInclude.status, "could-not-analyse", label);
    assert.equal(badInclude.configMissing, false, label);
    assert.equal(badInclude.unrecognizedInclude, true, label);
    assert.equal(
      badInclude.reason,
      "vitest.config.js test.include is missing or not a non-empty string array",
      label,
    );
  }

  writeFileSync(
    path.join(brokenDir, "vitest.config.js"),
    'module.exports = { test: { include: ["tests/*.test.js"], exclude: "ignored" } };\n',
  );
  const badExclude = discoverVitestFiles(brokenDir);
  assert.equal(badExclude.status, "could-not-analyse");
  assert.equal(badExclude.configMissing, false);
  assert.equal(badExclude.unrecognizedInclude, true);
  assert.equal(badExclude.reason, "vitest.config.js test.exclude is not a string array");

  writeFileSync(
    path.join(brokenDir, "vitest.config.js"),
    'module.exports = { test: { include: ["tests/*.test.js"] } };\n',
  );
  const zeroMatches = discoverVitestFiles(brokenDir);
  assert.deepEqual(zeroMatches, {
    status: "could-not-analyse",
    files: [],
    configMissing: false,
    unrecognizedInclude: false,
    reason: "vitest.config.js test.include matched 0 files",
  });

  const planRes = runShadowPlan({
    root: brokenDir,
    baseSha: "1111111111111111111111111111111111111111",
    headSha: "2222222222222222222222222222222222222222",
    cliBin: "no-mistakes",
    spawnSyncFn: () => ({
      status: 0,
      signal: null,
      stdout: JSON.stringify({ changed_files: [], selected_tests: [], warnings: [] }),
      stderr: "",
    }),
  });
  assert.equal(planRes.summary.vitestPlan.totalVitestFilesCount, null);
  assert.equal(planRes.summary.vitestPlan.vitestInventoryStatus, "could-not-analyse");
  assert.equal(planRes.summary.vitestPlan.vitestConfigMissing, false);
  assert.equal(planRes.summary.vitestPlan.vitestUnrecognizedInclude, false);
  assert.equal(
    planRes.summary.vitestPlan.vitestInventoryUnavailableReason,
    "vitest.config.js test.include matched 0 files",
  );
  assert.match(
    planRes.markdown,
    /could-not-analyse — Vitest inventory unavailable: vitest\.config\.js test\.include matched 0 files/,
  );
  assert.doesNotMatch(planRes.markdown, /0 \/ 0/);
});

test("runShadowPlan writes JSON artifacts, summary markdown, and step summary on success", (t) => {
  const dir = createTempRepo(t);
  const stepSummaryPath = path.join(dir, "step-summary.md");
  const calls = [];
  const spawnSyncFn = (bin, args) => {
    calls.push({ bin, args });
    if (args[0] === "impacted-checks") {
      return {
        status: 0,
        signal: null,
        stdout: JSON.stringify({
          changed_files: ["packages/pkg-a/index.js"],
          checks: [
            {
              name: "vitest",
              kind: "test",
              command: ["vitest", "tests/js/top.test.js"],
              files: ["tests/js/top.test.js"],
            },
          ],
          warnings: [],
          fallback_triggered: false,
        }),
        stderr:
          "[timing] prepare: 50.000ms\n[timing] graph: 30.000ms\n[timing] select.vitest: 5.000ms\n[timing] total: 85.000ms\n",
      };
    }
    return {
      status: 0,
      signal: null,
      stdout: JSON.stringify({
        changed_files: ["packages/pkg-a/index.js"],
        selected_tests: [
          {
            test_file: "tests/js/top.test.js",
            confidence: "high",
            reasons: [
              {
                changed_file: "packages/pkg-a/index.js",
                path: ["packages/pkg-a/index.js", "tests/js/top.test.js"],
                via: ["dependency"],
              },
            ],
          },
        ],
        warnings: [],
        fallback_triggered: true,
        fallback_reason: "vitest setup changed",
        incomplete: [{ kind: "dependency-baseline-missing", files: ["package.json"] }],
        execution_targets: [{ runner: "vitest", test_files: ["tests/js/top.test.js"] }],
      }),
      stderr: "[timing] total: 60.000ms\n",
    };
  };

  const { summary, outDir } = runShadowPlan({
    root: dir,
    baseSha: "1111111111111111111111111111111111111111",
    headSha: "2222222222222222222222222222222222222222",
    cliBin: "no-mistakes",
    outDir: "target/shadow-out",
    stepSummaryPath,
    spawnSyncFn,
  });

  assert.equal(calls.length, 2);
  assert.equal(calls[0].args[0], "impacted-checks");
  assert.equal(calls[1].args[0], "tests");
  assert.equal(summary.changedFilesCount, 1);
  assert.equal(summary.vitestPlan.selectedFilesCount, 1);
  assert.equal(summary.vitestPlan.totalVitestFilesCount, 3);
  assert.equal(summary.vitestPlan.fallbackTriggered, true);
  assert.equal(summary.vitestPlan.incompleteCount, 1);
  assert.equal(summary.impactedChecks.timingsMs.prepare, 50);

  for (const name of [
    "impacted-checks.json",
    "vitest-plan.json",
    "shadow-plan-summary.json",
    "shadow-plan-summary.md",
  ]) {
    assert.ok(readFileSync(path.join(outDir, name), "utf8").length > 0, name);
  }
  const md = readFileSync(stepSummaryPath, "utf8");
  assert.match(md, /1 \/ 3` files/);
  assert.match(md, /vitest setup changed/);
  assert.match(md, /dependency-baseline-missing/);
});

test("runShadowPlan records non-zero planner exit and invalid JSON without failing shadow mode", (t) => {
  const dir = createTempRepo(t);
  const spawnSyncFn = (_bin, args) => {
    if (args[0] === "impacted-checks") {
      return {
        status: 2,
        signal: null,
        stdout: "{not-json",
        stderr: "error: shallow history [git-shallow-history]\n",
      };
    }
    return { status: 0, signal: null, stdout: "bad-json", stderr: "" };
  };

  const { summary, markdown, outDir } = runShadowPlan({
    root: dir,
    baseSha: "1111111111111111111111111111111111111111",
    headSha: "2222222222222222222222222222222222222222",
    cliBin: "no-mistakes",
    spawnSyncFn,
  });

  assert.equal(summary.impactedChecks.ok, false);
  assert.equal(summary.impactedChecks.exitCode, 2);
  assert.match(summary.impactedChecks.error, /Exited with code 2/);
  assert.equal(summary.vitestPlan.ok, false);
  assert.match(summary.vitestPlan.error, /Invalid JSON stdout/);
  assert.match(markdown, /### Planner errors/);
  const recorded = JSON.parse(readFileSync(path.join(outDir, "impacted-checks.json"), "utf8"));
  assert.equal(recorded.ok, false);
  assert.equal(recorded.exitCode, 2);
});

test("runShadowPlan throws on missing CLI binary or missing SHAs", (t) => {
  const dir = createTempRepo(t);
  assert.throws(
    () => runShadowPlan({ root: dir, baseSha: "", headSha: "abc" }),
    /BASE_SHA and HEAD_SHA/,
  );
  assert.throws(
    () =>
      runShadowPlan({
        root: dir,
        baseSha: "1111111111111111111111111111111111111111",
        headSha: "2222222222222222222222222222222222222222",
        cliBin: "missing-no-mistakes-bin",
        spawnSyncFn: () => ({ error: Object.assign(new Error("ENOENT"), { code: "ENOENT" }) }),
      }),
    /CLI binary not found/,
  );
});

test("runShadowPlan records empty stdout, spawn errors, signals, warnings, and list caps", (t) => {
  const dir = createTempRepo(t);
  const spawnVariants = [
    () => ({ status: 0, signal: null, stdout: "", stderr: "" }),
    () => ({ error: new Error("EACCES permission denied"), status: null, signal: null }),
  ];
  let idx = 0;
  const edgeRes = runShadowPlan({
    root: dir,
    baseSha: "1111111111111111111111111111111111111111",
    headSha: "2222222222222222222222222222222222222222",
    cliBin: "bin/mock-cli",
    spawnSyncFn: () => spawnVariants[idx++](),
  });
  assert.equal(edgeRes.summary.impactedChecks.error, "Empty stdout from planner");
  assert.equal(edgeRes.summary.vitestPlan.error, "EACCES permission denied");

  const emptyCfgDir = mkdtempSync(path.join(tmpdir(), "shadow-empty-"));
  t.after(() => rmSync(emptyCfgDir, { recursive: true, force: true }));
  const makeItems = (prefix, count) =>
    Array.from({ length: count }, (_, i) => ({
      name: `${prefix}-${i}`,
      kind: "test",
      command: ["vitest", `${prefix}-${i}`],
      test_file: `tests/${prefix}-${i}.test.js`,
      confidence: "medium",
      reasons: [],
      type: "warn",
      message: `warning ${i}`,
    }));
  const manyChecks = makeItems("chk", 42);
  const manyTests = makeItems("vit", 42);
  const manyWarnings = makeItems("wrn", 22);
  const fullRes = runShadowPlan({
    root: emptyCfgDir,
    baseSha: "1111111111111111111111111111111111111111",
    headSha: "2222222222222222222222222222222222222222",
    cliBin: "no-mistakes",
    spawnSyncFn: (_bin, args) => {
      if (args[0] === "impacted-checks") {
        return {
          status: 1,
          signal: "SIGTERM",
          stdout: JSON.stringify({ checks: manyChecks, warnings: manyWarnings }),
          stderr: "",
        };
      }
      return {
        status: 0,
        signal: null,
        stdout: JSON.stringify({ selected_tests: manyTests, warnings: manyWarnings }),
        stderr: "",
      };
    },
  });
  assert.match(fullRes.summary.impactedChecks.error, /Exited with code 1 \(signal SIGTERM\)/);
  assert.equal(fullRes.summary.vitestPlan.totalVitestFilesCount, null);
  assert.equal(fullRes.summary.vitestPlan.vitestInventoryStatus, "could-not-analyse");
  assert.equal(fullRes.summary.vitestPlan.vitestConfigMissing, true);
  assert.equal(fullRes.summary.vitestPlan.vitestUnrecognizedInclude, false);
  assert.equal(
    fullRes.summary.vitestPlan.vitestInventoryUnavailableReason,
    "vitest.config.js not found",
  );
  assert.equal(fullRes.summary.vitestPlan.selectedFraction, null);
  assert.match(
    fullRes.markdown,
    /could-not-analyse — Vitest inventory unavailable: vitest\.config\.js not found/,
  );
  assert.doesNotMatch(fullRes.markdown, /\/ 0`/);
  assert.match(fullRes.markdown, /### Warnings/);
  assert.match(fullRes.markdown, /\.\.\. and 2 more/);
  assert.match(fullRes.markdown, /\.\.\. and 4 more/);

  const baseRenderSummary = {
    baseSha: "aaa",
    headSha: "bbb",
    changedFilesCount: 0,
    impactedChecks: {
      ok: true,
      exitCode: 0,
      wallMs: 1,
      timingsMs: {},
      checksCount: 0,
      checks: [],
      fallbackTriggered: false,
      warningsCount: 0,
      warnings: [],
    },
    vitestPlan: {
      ok: true,
      exitCode: 0,
      wallMs: 1,
      timingsMs: {},
      selectedFilesCount: 0,
      totalVitestFilesCount: 3,
      selectedFraction: 0,
      vitestInventoryStatus: "ok",
      vitestInventoryUnavailableReason: null,
      fallbackTriggered: false,
      fallbackReason: null,
      incompleteCount: 0,
      incomplete: [],
      warningsCount: 0,
      warnings: [],
    },
  };
  const emptyMd = renderMarkdown(baseRenderSummary, {});
  assert.match(emptyMd, /### Impacted checks\n\n- \(none\)/);
  assert.match(emptyMd, /### Selected Vitest files \(0 \/ 3\)\n\n- \(none\)/);

  const unavailableMd = renderMarkdown(
    {
      ...baseRenderSummary,
      vitestPlan: {
        ...baseRenderSummary.vitestPlan,
        totalVitestFilesCount: null,
        selectedFraction: null,
        vitestInventoryStatus: "could-not-analyse",
        vitestInventoryUnavailableReason: "vitest.config.js not found",
      },
    },
    {},
  );
  assert.match(
    unavailableMd,
    /could-not-analyse — Vitest inventory unavailable: vitest\.config\.js not found/,
  );
  assert.doesNotMatch(unavailableMd, /0 \/ 0/);

  const naFractionMd = renderMarkdown(
    {
      ...baseRenderSummary,
      vitestPlan: {
        ...baseRenderSummary.vitestPlan,
        selectedFraction: null,
      },
    },
    {},
  );
  assert.match(naFractionMd, /0 \/ 3` files \(n\/a\)/);
});

test("parseCliArgs and CLI entrypoint parse flags and print summary markdown", (t) => {
  assert.deepEqual(
    parseCliArgs([
      "--root",
      ".",
      "--base",
      "aaa",
      "--head",
      "bbb",
      "--cli",
      "nm",
      "--out-dir",
      "out",
      "--timeout",
      "30",
    ]),
    {
      root: ".",
      baseSha: "aaa",
      headSha: "bbb",
      cliBin: "nm",
      outDir: "out",
      timeoutSeconds: 30,
    },
  );
  assert.throws(() => parseCliArgs(["--base"]), /Invalid argument/);
  assert.throws(() => parseCliArgs(["--unknown", "x"]), /Unknown flag/);

  const dir = createTempRepo(t);
  const mockCli = path.join(dir, "mock-cli");
  writeFileSync(
    mockCli,
    [
      "#!/usr/bin/env node",
      "const cmd = process.argv[2];",
      'if (cmd === "impacted-checks") process.stdout.write(JSON.stringify({ changed_files: [], checks: [], warnings: [] }));',
      "else process.stdout.write(JSON.stringify({ changed_files: [], selected_tests: [], warnings: [], incomplete: [], execution_targets: [] }));",
    ].join("\n"),
  );
  chmodSync(mockCli, 0o755);
  const stdout = execFileSync(
    process.execPath,
    [
      path.join(import.meta.dirname, "shadow-test-plan.mts"),
      "--root",
      dir,
      "--base",
      "1111111111111111111111111111111111111111",
      "--head",
      "2222222222222222222222222222222222222222",
      "--cli",
      mockCli,
      "--out-dir",
      "out",
      "--timeout",
      "15",
    ],
    { encoding: "utf8" },
  );
  assert.match(stdout, /## Shadow test planning/);
});

test("ci.yml wires shadow-test-plan on pull_request only without gating tests or altering shards", () => {
  const ci = readWorkflow(path.join(repoRoot, ".github/workflows/ci.yml"));
  const job = ci.jobs["shadow-test-plan"];
  assert.ok(job, "shadow-test-plan job must exist");
  assert.equal(job.name, "Shadow test planning");
  assert.deepEqual(job.needs, ["changes", "linux-runtime"]);
  assert.equal(job["runs-on"], "ubuntu-slim");
  assert.deepEqual(job.permissions, { contents: "read", actions: "read" });
  assert.match(job.if, /github\.event_name == 'pull_request'/);
  assert.match(job.if, /!cancelled\(\)/);
  assert.match(job.if, /needs\.linux-runtime\.result == 'success'/);

  const stepBudgets = job.steps.map((s) => s["timeout-minutes"]);
  assert.ok(stepBudgets.every((m) => typeof m === "number" && m > 0));
  assert.ok(job["timeout-minutes"] >= Math.max(...stepBudgets));
  assert.ok(job["timeout-minutes"] < stepBudgets.reduce((a, b) => a + b, 0));
  assert.ok(job["timeout-minutes"] <= 30);

  assert.ok(job.steps.every((s) => !s.uses?.startsWith("pnpm/setup@")));
  const checkout = job.steps.find((s) => s.uses?.startsWith("actions/checkout@"));
  assert.equal(checkout.with["persist-credentials"], false);
  assert.equal(checkout.with["fetch-depth"], 2);

  const diffRangeStep = job.steps.find((s) => s.id === "diff-range");
  assert.ok(diffRangeStep, "diff-range step must exist");
  assert.match(diffRangeStep.run, /git rev-parse --verify HEAD\^1/);
  assert.match(diffRangeStep.run, /git rev-parse --verify HEAD/);

  const runStep = job.steps.find((s) => s.name === "Run shadow test planner");
  assert.equal(runStep.run, "node .github/scripts/shadow-test-plan.mts");
  assert.equal(runStep.env.BASE_SHA, "${{ steps.diff-range.outputs.base-sha }}");
  assert.equal(runStep.env.HEAD_SHA, "${{ steps.diff-range.outputs.head-sha }}");

  const upload = job.steps.find((s) => s.uses?.startsWith("actions/upload-artifact@"));
  assert.equal(upload.with.name, "shadow-test-plan");
  assert.equal(upload.with.path, "target/shadow-test-plan");
  assert.equal(upload.with["retention-days"], 14);
  assert.equal(upload.with["if-no-files-found"], "warn");

  for (const gate of ["tests-gate", "quality", "retain-caches", "retain-caches-linux"]) {
    assert.ok(
      !ci.jobs[gate].needs.includes("shadow-test-plan"),
      `${gate} must not depend on shadow-test-plan`,
    );
  }
  assert.equal(ci.jobs["javascript-shards"].needs, "changes");
  assert.match(
    ci.jobs["quality-source"].steps.find((s) => s.name === "Test GitHub scripts").run,
    /node \.github\/scripts\/node-test-lcov\.mts run scripts -- '\.github\/scripts\/\*\*\/\*\.test\.mts'/,
  );
});

test("depth-2 synthetic merge commit HEAD^1..HEAD isolates PR dependency edits from base-branch bumps", (t) => {
  const work = mkdtempSync(path.join(tmpdir(), "shadow-merge-range-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  const remote = path.join(work, "remote.git");
  const seed = path.join(work, "seed");
  const shallow = path.join(work, "shallow");
  const git = (cwd, args) =>
    execFileSync(
      "git",
      [
        "-C",
        cwd,
        "-c",
        "user.email=t@example.com",
        "-c",
        "user.name=t",
        "-c",
        "commit.gpgsign=false",
        ...args,
      ],
      { encoding: "utf8" },
    ).trim();

  git(work, ["init", "--bare", "-q", remote]);
  git(work, ["init", "-q", "-b", "main", seed]);
  git(seed, ["remote", "add", "origin", remote]);
  const writePkg = (depA, depB) =>
    writeFileSync(
      path.join(seed, "package.json"),
      JSON.stringify({ name: "app", dependencies: { depA }, devDependencies: { depB } }, null, 2),
    );
  writePkg("1.0.0", "1.0.0");
  writeFileSync(
    path.join(seed, "vitest.config.js"),
    "module.exports = { test: { include: [] } };\n",
  );
  git(seed, ["add", "."]);
  git(seed, ["commit", "-qm", "init"]);

  git(seed, ["checkout", "-qb", "pr"]);
  writePkg("1.0.0", "2.0.0");
  git(seed, ["add", "package.json"]);
  git(seed, ["commit", "-qm", "pr bumps depB"]);

  git(seed, ["checkout", "-q", "main"]);
  writePkg("2.0.0", "1.0.0");
  git(seed, ["add", "package.json"]);
  git(seed, ["commit", "-qm", "main bumps depA"]);

  git(seed, ["checkout", "-qb", "pr-merge", "main"]);
  git(seed, ["merge", "--no-ff", "-q", "pr", "-m", "merge pr"]);
  git(seed, ["push", "-q", "origin", "pr-merge"]);

  git(work, ["clone", "-q", "--no-local", "--depth=2", "--branch", "pr-merge", remote, shallow]);
  const baseSha = git(shallow, ["rev-parse", "--verify", "HEAD^1"]);
  const headSha = git(shallow, ["rev-parse", "--verify", "HEAD"]);
  const basePkg = JSON.parse(git(shallow, ["show", `${baseSha}:package.json`]));
  const headPkg = JSON.parse(git(shallow, ["show", `${headSha}:package.json`]));
  assert.equal(basePkg.dependencies.depA, headPkg.dependencies.depA);
  assert.notEqual(basePkg.devDependencies.depB, headPkg.devDependencies.depB);
  assert.equal(git(shallow, ["diff", "--name-only", `${baseSha}...${headSha}`]), "package.json");
});
