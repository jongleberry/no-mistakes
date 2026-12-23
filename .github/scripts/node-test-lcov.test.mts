import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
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
import { stripTypeScriptTypes } from "node:module";
import path from "node:path";
import { test } from "node:test";
import { Linter } from "eslint";
import { parse } from "yaml";
import {
  applyChildOutcome,
  buildTestArgs,
  mergeLcovParts,
  normalizeSourcePath,
  parseRunArgs,
  readSuiteTag,
  resolveLcovDir,
  resolveTestFiles,
  runCli,
  runNodeTests,
  validatePartName,
} from "./node-test-lcov.mts";

const scriptPath = path.join(import.meta.dirname, "node-test-lcov.mts");
const fixtureRoot = path.join(import.meta.dirname, "fixtures/node-test-lcov");

function cleanNodeEnv(overrides = {}) {
  const env = { ...process.env };
  delete env.NODE_TEST_CONTEXT;
  delete env.NODE_V8_COVERAGE;
  delete env.NODE_TEST_LCOV_DIR;
  delete env.GITHUB_EVENT_NAME;
  return { ...env, ...overrides };
}

function makeFixtureRepo(t) {
  const work = mkdtempSync(path.join(tmpdir(), "node-test-lcov-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  cpSync(fixtureRoot, work, { recursive: true });
  return work;
}

test("run collects repo-relative script LCOV on pull_request and excludes tests and fixtures", (t) => {
  const work = makeFixtureRepo(t);
  // Add an excluded fixture file inside work/.github/scripts/fixtures to prove exclusion works.
  mkdirSync(path.join(work, ".github/scripts/fixtures"), { recursive: true });
  writeFileSync(
    path.join(work, ".github/scripts/fixtures/ignored.cjs"),
    "module.exports = () => 1;\n",
  );

  const result = spawnSync(
    process.execPath,
    [scriptPath, "run", "sample", "--", ".github/scripts/sample.test.mts"],
    {
      cwd: work,
      encoding: "utf8",
      env: cleanNodeEnv({ GITHUB_EVENT_NAME: "pull_request" }),
    },
  );
  assert.equal(result.status, 0, result.stderr);

  const lcovFile = path.join(work, ".coverage-patch/scripts/parts/sample.lcov");
  assert.equal(existsSync(lcovFile), true);
  const lcov = readFileSync(lcovFile, "utf8");
  assert.match(lcov, /^SF:\.github\/scripts\/sample\.mts$/m);
  assert.match(lcov, /^FNDA:2,formatGreeting$/m);
  assert.match(lcov, /^FNDA:1,runCliGreeting$/m);
  assert.doesNotMatch(lcov, /sample\.test\.mts/);
  assert.doesNotMatch(lcov, /fixtures\//);
});

test("run writes to NODE_TEST_LCOV_DIR when set outside pull_request", (t) => {
  const work = makeFixtureRepo(t);
  const customDir = path.join(work, "custom-parts");
  const result = spawnSync(
    process.execPath,
    [scriptPath, "run", "custom-part", "--", ".github/scripts/sample.test.mts"],
    {
      cwd: work,
      encoding: "utf8",
      env: cleanNodeEnv({ GITHUB_EVENT_NAME: "workflow_dispatch", NODE_TEST_LCOV_DIR: customDir }),
    },
  );
  assert.equal(result.status, 0, result.stderr);
  assert.equal(existsSync(path.join(customDir, "custom-part.lcov")), true);
});

test("run skips coverage instrumentation outside pull_request when NODE_TEST_LCOV_DIR is unset", (t) => {
  const work = makeFixtureRepo(t);
  for (const event of ["merge_group", "workflow_dispatch", "push"]) {
    const result = spawnSync(
      process.execPath,
      [scriptPath, "run", "plain", "--", ".github/scripts/sample.test.mts"],
      {
        cwd: work,
        encoding: "utf8",
        env: cleanNodeEnv({ GITHUB_EVENT_NAME: event }),
      },
    );
    assert.equal(result.status, 0, `${event}: ${result.stderr}`);
    assert.equal(existsSync(path.join(work, ".coverage-patch")), false, event);
  }
});

test("run propagates child non-zero exit code, signals, and spawn errors", (t) => {
  const work = makeFixtureRepo(t);
  const failed = spawnSync(
    process.execPath,
    [scriptPath, "run", "fail-part", "--", ".github/scripts/sample.test.mts"],
    {
      cwd: work,
      encoding: "utf8",
      env: cleanNodeEnv({ GITHUB_EVENT_NAME: "merge_group", FAIL_SAMPLE: "1" }),
    },
  );
  assert.equal(failed.status, 1);

  let signaled = null;
  assert.equal(
    applyChildOutcome({ status: null, signal: "SIGTERM" }, (sig) => {
      signaled = sig;
    }),
    1,
  );
  assert.equal(signaled, "SIGTERM");
  assert.equal(applyChildOutcome({ status: null, signal: null }), 1);

  const existingSample = path.join(fixtureRoot, ".github/scripts/sample.test.mts");
  assert.throws(
    () =>
      runNodeTests(["unit", "--", existingSample], {
        env: {},
        spawn: () => ({ error: new Error("enoent") }),
      }),
    /enoent/,
  );
  assert.throws(
    () => runNodeTests(["unit", "--", path.join(work, "missing.test.cjs")]),
    /Missing test file:/,
  );
});

test("helper parsing validates part names, coverage dir resolution, and CLI args", () => {
  assert.equal(validatePartName("parallel-ci-contracts"), "parallel-ci-contracts");
  for (const bad of ["", ".", "..", "a/b", "a\\b", "part..name"]) {
    assert.throws(() => validatePartName(bad), /Invalid LCOV part name/);
  }
  assert.equal(resolveLcovDir({}), null);
  assert.equal(
    resolveLcovDir({ GITHUB_EVENT_NAME: "pull_request" }),
    ".coverage-patch/scripts/parts",
  );
  assert.equal(resolveLcovDir({ NODE_TEST_LCOV_DIR: "/tmp/out" }), "/tmp/out");
  assert.deepEqual(buildTestArgs("p", ["a.test.cjs"], null), ["--test", "a.test.cjs"]);
  assert.throws(() => runNodeTests(["p", "a.test.cjs"]), /usage:/);
  assert.throws(() => runCli(["merge", "only-one"]), /usage:/);
  assert.throws(() => runCli(["unknown"]), /usage:/);

  const cliBad = spawnSync(process.execPath, [scriptPath, "unknown"], { encoding: "utf8" });
  assert.equal(cliBad.status, 1);
  assert.match(cliBad.stderr, /node-test-lcov failed:/);
});

test("merge normalizes POSIX, Windows, and workspace-prefixed SF lines deterministically", (t) => {
  const work = mkdtempSync(path.join(tmpdir(), "node-test-lcov-merge-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  const partsDir = path.join(work, "parts");
  mkdirSync(partsDir);

  // Sorted order: 01-empty (skipped TN-only), 02-win, 03-posix.
  writeFileSync(path.join(partsDir, "01-empty.lcov"), "TN:\n");
  writeFileSync(
    path.join(partsDir, "02-win.lcov"),
    [
      "TN:",
      "SF:c:\\actions\\_work\\no-mistakes\\no-mistakes\\.github\\scripts\\win.cjs",
      "DA:1,2",
      "end_of_record",
      "SF:file:///C:/actions/_work/no-mistakes/no-mistakes/.github/scripts/url.cjs",
      "BRDA:3,0,0,1",
      "end_of_record",
      "",
    ].join("\r\n"),
  );
  writeFileSync(
    path.join(partsDir, "03-posix.lcov"),
    [
      "SF:/github/workspace/.github/scripts/posix.cjs",
      "FN:1,main",
      "FNDA:1,main",
      "DA:1,1",
      "end_of_record",
      "SF:./.github/scripts/rel.cjs",
      "DA:1,3",
      "end_of_record",
      "",
    ].join("\n"),
  );

  const outFile = path.join(work, "out/lcov.info");
  const cliMerge = spawnSync(process.execPath, [scriptPath, "merge", partsDir, outFile], {
    cwd: work,
    encoding: "utf8",
    env: cleanNodeEnv({
      GITHUB_WORKSPACE: "C:\\actions\\_work\\no-mistakes\\no-mistakes",
    }),
  });
  assert.equal(cliMerge.status, 0, cliMerge.stderr);

  const merged = readFileSync(outFile, "utf8");
  assert.doesNotMatch(merged, /^TN:\n$/m);
  assert.match(merged, /^SF:\.github\/scripts\/win\.cjs$/m);
  assert.match(merged, /^SF:\.github\/scripts\/url\.cjs$/m);
  // /github/workspace prefix is normalized when passed as a workspace root below.
  assert.equal(
    normalizeSourcePath("/github/workspace/.github/scripts/posix.cjs", ["/github/workspace"]),
    ".github/scripts/posix.cjs",
  );
  assert.equal(
    normalizeSourcePath("file:///github/workspace/.github/scripts/posix.cjs", [
      "/github/workspace",
    ]),
    ".github/scripts/posix.cjs",
  );
  assert.match(merged, /^SF:\.github\/scripts\/rel\.cjs$/m);
  assert.ok(merged.indexOf("win.cjs") < merged.indexOf("rel.cjs"));
});

test("glob discovery filters by ci-suite tag, skips fixtures by default, and fails closed on empty matches", () => {
  const defaultScripts = resolveTestFiles([".github/scripts/**/*.test.mts"]);
  assert.ok(defaultScripts.includes(".github/scripts/node-test-lcov.test.mts"));
  assert.ok(!defaultScripts.includes(".github/scripts/export-tests-dir-lcov.test.mts"));
  assert.ok(!defaultScripts.includes(".github/scripts/frontend-lifecycle.test.mts"));
  assert.ok(!defaultScripts.some((file) => file.includes("/fixtures/")));

  const rustSuite = resolveTestFiles([".github/scripts/**/*.test.mts"], "rust-coverage");
  assert.deepEqual(rustSuite, [
    ".github/scripts/export-tests-dir-lcov.test.mts",
    ".github/scripts/native-lcov.test.mts",
    ".github/scripts/rust-profile-pooling.test.mts",
  ]);
  assert.equal(readSuiteTag(".github/scripts/native-lcov.test.mts"), "rust-coverage");
  assert.equal(readSuiteTag(".github/scripts/node-test-lcov.test.mts"), null);

  assert.deepEqual(parseRunArgs(["scripts", "--suite", "rust-coverage", "--", "*.test.mts"]), {
    part: "scripts",
    suite: "rust-coverage",
    tag: null,
    noLcov: false,
    inputs: ["*.test.mts"],
  });
  assert.deepEqual(
    parseRunArgs(["native-diagnostics", "--tag", "windows-native", "--no-lcov", "--", "*.test.mts"]),
    {
      part: "native-diagnostics",
      suite: null,
      tag: "windows-native",
      noLcov: true,
      inputs: ["*.test.mts"],
    },
  );
  const windowsNative = resolveTestFiles([".github/scripts/**/*.test.mts"], null, "windows-native");
  assert.ok(windowsNative.includes(".github/scripts/build-native.test.mts"));
  assert.ok(windowsNative.includes(".github/scripts/cargo-cache-inputs.test.mts"));
  assert.ok(windowsNative.includes(".github/scripts/native-build-output.test.mts"));
  assert.throws(
    () => resolveTestFiles([".github/scripts/**/*.test.mts"], null, "nonexistent-tag"),
    /No test files matched tag/,
  );
  let capturedArgs = null;
  runNodeTests(["native-diagnostics", "--tag", "windows-native", "--no-lcov", "--", ".github/scripts/build-native.test.mts"], {
    env: { GITHUB_EVENT_NAME: "pull_request" },
    spawn: (_exec, args) => {
      capturedArgs = args;
      return { status: 0, signal: null };
    },
  });
  assert.deepEqual(capturedArgs, ["--test", ".github/scripts/build-native.test.mts"]);
  assert.throws(() => parseRunArgs(["scripts", "--bad", "x", "--", "a.mts"]), /usage:/);
  assert.throws(() => resolveTestFiles([".github/scripts/does-not-exist-*.test.mts"]), /No test files matched/);
  assert.throws(() => resolveTestFiles([".github/scripts/**/*.test.mts"], "nonexistent-suite"), /No test files matched suite/);
});

test("merge fails closed when parts dir, lcov files, or non-empty script records are missing", (t) => {
  const work = mkdtempSync(path.join(tmpdir(), "node-test-lcov-fail-"));
  t.after(() => rmSync(work, { recursive: true, force: true }));
  const out = path.join(work, "lcov.info");

  assert.throws(() => mergeLcovParts(path.join(work, "missing"), out), /missing/);

  const partsDir = path.join(work, "parts");
  mkdirSync(partsDir);
  assert.throws(() => mergeLcovParts(partsDir, out), /No LCOV part files found/);

  writeFileSync(path.join(partsDir, "empty-tn.lcov"), "TN:\n");
  assert.throws(() => mergeLcovParts(partsDir, out), /No non-empty \.github\/scripts\/ LCOV/);

  writeFileSync(
    path.join(partsDir, "placeholder.lcov"),
    "SF:.github/scripts/empty.cjs\nend_of_record\n",
  );
  assert.throws(() => mergeLcovParts(partsDir, out), /No non-empty \.github\/scripts\/ LCOV/);

  writeFileSync(
    path.join(partsDir, "other.lcov"),
    "SF:packages/x/index.js\nDA:1,1\nend_of_record\n",
  );
  assert.throws(() => mergeLcovParts(partsDir, out), /No non-empty \.github\/scripts\/ LCOV/);

  // Non-empty script record succeeds, and write error cleans up temp file.
  writeFileSync(
    path.join(partsDir, "valid.lcov"),
    "SF:.github/scripts/ok.cjs\nDA:1,1\nend_of_record\n",
  );
  const dirTarget = path.join(work, "occupied");
  mkdirSync(dirTarget);
  assert.throws(() => mergeLcovParts(partsDir, dirTarget));
  assert.equal(existsSync(`${dirTarget}.tmp-${process.pid}`), false);
});

// The test files one `node --test` entry loads: itself and the test files it imports for effect.
function loadedTestFiles(entry: string): string[] {
  const imported: string[] = [];
  const collect = {
    create: () => ({
      ImportDeclaration(node) {
        const source = node.source.value;
        if (source.endsWith(".test.mts")) {
          imported.push(path.posix.join(path.posix.dirname(entry), source));
        }
      },
    }),
  };
  const messages = new Linter().verify(stripTypeScriptTypes(readFileSync(entry, "utf8")), {
    plugins: { local: { rules: { collect } } },
    rules: { "local/collect": "error" },
  });
  assert.deepEqual(messages, [], entry);
  return [entry, ...imported.flatMap(loadedTestFiles)];
}

test("each rust-selectors file runs exactly once, in the selector step", () => {
  const tagged = resolveTestFiles([".github/scripts/**/*.test.mts"], "rust-selectors");
  for (const [workflow, job] of [
    ["ci.yml", "quality-source"],
    ["quality-main.yml", "source"],
  ]) {
    const file = path.join(import.meta.dirname, "../workflows", workflow);
    const runs = parse(readFileSync(file, "utf8"))
      .jobs[job].steps.map((step) => step.run ?? "")
      .filter((run) => run.startsWith("node .github/scripts/node-test-lcov.mts run "))
      .map((run) => {
        const words = run.trim().split(" ").slice(3);
        const { part, suite, tag, inputs } = parseRunArgs(words.map((w) => w.replaceAll("'", "")));
        const files = resolveTestFiles(inputs, suite, tag).flatMap(loadedTestFiles);
        return { part, suite, files };
      });
    const selectors = runs.filter((run) => run.suite === "rust-selectors");
    assert.deepEqual(selectors.flatMap((run) => run.files).sort(), tagged, workflow);
    const all = runs.flatMap((run) => run.files);
    assert.deepEqual(all, [...new Set(all)], `${workflow} runs a test file twice`);
    // Each step writes its own LCOV part, so none overwrites another.
    assert.equal(new Set(runs.map((run) => run.part)).size, runs.length, workflow);
  }
});
