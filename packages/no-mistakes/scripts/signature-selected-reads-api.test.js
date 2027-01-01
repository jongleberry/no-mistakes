const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { dirname, join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "signature callers narrow proven reads while file impact stays conservative",
  { skip: !addon?.endsWith(".node"), timeout: 30000 },
  async () => {
    const root = join(__dirname, "../../../fixtures/napi/signature-selected-reads");
    const cli =
      process.env.NO_MISTAKES_TEST_CLI_PATH ||
      join(dirname(addon), process.platform === "win32" ? "no-mistakes.exe" : "no-mistakes");
    const run = (...args) =>
      JSON.parse(
        execFileSync(cli, [...args, "--root", root, "--format", "json"], { encoding: "utf8" }),
      );
    const reports = [
      ["a.ts", "seed"],
      ["b.ts", "run"],
      ["b.ts", "skip"],
    ].map(([file, symbol]) => ({
      type: "symbols",
      files: [file],
      mode: "signature-impact",
      symbol,
    }));
    const batch = await require("../index.js").analyzeProject({ root, reports });
    const results = batch.reports.map(({ result }) => result);
    for (const [i, report] of reports.entries()) {
      assert.deepEqual(
        results[i],
        run("symbols", report.files[0], "--mode", report.mode, "--symbol", report.symbol),
      );
    }
    const [seed, runImpact, skip] = results;
    const wrappers = seed.productionCallers.filter((c) => c.symbol === "wrap").map((c) => c.file);
    assert.deepEqual(wrappers.sort(), ["alias.ts", "direct.ts", "indexed.ts", "namespace.ts"]);
    assert.deepEqual(
      seed.productionCallers.filter((c) => c.file === "both.ts").map((c) => c.symbol),
      ["selected"],
    );
    const callers = runImpact.testCallers.map((c) => c.file);
    assert.deepEqual(callers.sort(), [
      "actual.test.ts",
      "computed.test.ts",
      "doMock-actual.test.ts",
      "doMock-original.test.ts",
      "doMock-string.test.ts",
      "escape.test.ts",
      "mixed.test.ts",
      "mock-actual.test.ts",
      "mock-original.test.ts",
      "mock-string.test.ts",
      "shadow.test.ts",
      "unknown.test.ts",
    ]);
    assert.ok(skip.testCallers.some((c) => c.file === "spy.test.ts"));
    const dependents = run("dependents", "b.ts");
    const plan = run(
      "tests",
      "plan",
      "vitest",
      "--changed-file",
      "b.ts",
      "--full-suite-threshold",
      "off",
    );
    for (const file of ["spy.test.ts", "mock-stub.test.ts", "doMock-stub.test.ts"]) {
      assert.ok(
        dependents.files.some((f) => f.path === file),
        file,
      );
      assert.ok(
        plan.selected_tests.some((t) => t.test_file === file),
        file,
      );
    }
  },
);
