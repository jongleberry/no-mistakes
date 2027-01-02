const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { join, dirname } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addon = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;
const compiled = addon?.endsWith(".node");

test(
  "compiled namespace type barrels preserve effects and aggregate parity",
  { skip: !compiled },
  async () => {
    const root = join(
      __dirname,
      "../../../test-cases/rules/query-reached-per-item/namespace-types-fixture",
    );
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const options = { root, kind: "postgres", entry: "src/entry.mts" };
    const pending = cjs.effects(options);
    assert.equal(typeof pending.then, "function");
    const effects = await pending;
    assert.equal(effects.callSites.length, 3);
    assert.deepEqual(await esm.effects(options), effects);
    const check = await cjs.check({ root });
    assert.deepEqual(
      check.rules.map(({ file, line }) => [file, line]),
      [
        ["src/entry.mts", 8],
        ["src/entry.mts", 11],
        ["src/entry.mts", 14],
      ],
    );
    const reports = [
      { type: "effects", kind: "postgres", entry: "src/entry.mts" },
      { type: "check" },
    ];
    const aggregate = await cjs.analyzeProject({ root, reports });
    assert.deepEqual(
      aggregate.reports.map(({ result }) => result),
      [effects, check],
    );
    assert.deepEqual(await esm.analyzeProject({ root, reports }), aggregate);
  },
);

test(
  "compiled typed executors respect namespace and class type shadows",
  { skip: !compiled },
  async () => {
    const root = join(
      __dirname,
      "../../../test-cases/rules/query-reached-per-item/namespace-shadow-fixture",
    );
    const expected = require(join(root, "expected.json"));
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const reports = [];
    const results = [];
    for (const [entry, lines] of Object.entries(expected)) {
      const options = { root, kind: "postgres", entry };
      const pending = cjs.effects(options);
      assert.equal(typeof pending.then, "function");
      const result = await pending;
      assert.deepEqual(
        result.callSites.map(({ line }) => line),
        lines,
      );
      assert.ok(result.callSites.every(({ file }) => file === entry));
      assert.deepEqual(await esm.effects(options), result);
      reports.push({ type: "effects", kind: "postgres", entry });
      results.push(result);
    }
    const check = await cjs.check({ root });
    const wanted = Object.entries(expected).flatMap(([file, lines]) =>
      lines.map((line) => [file, line]),
    );
    assert.deepEqual(
      check.rules.map(({ file, line }) => [file, line]),
      wanted,
    );
    assert.deepEqual(await esm.check({ root }), check);
    reports.push({ type: "check" });
    results.push(check);
    const aggregate = await cjs.analyzeProject({ root, reports });
    assert.deepEqual(
      aggregate.reports.map(({ result }) => result),
      results,
    );
    assert.deepEqual(await esm.analyzeProject({ root, reports }), aggregate);
  },
);

test("a qualified typeof reads only the named namespace member", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(
    __dirname,
    "../../../test-cases/codebase-analysis/tests-impact-symbol/fixture/warbler",
  );
  for (const symbol of ["Wren", "Finch"]) {
    const report = await api.symbols({
      root,
      files: ["nest.ts"],
      mode: "signature-impact",
      symbol,
    });
    const expected = ["index.ts", "pass.ts", "spread.ts", "whole.ts"];
    if (symbol === "Finch") expected.push("read.ts", "target.ts");
    assert.deepEqual(report.productionCallers.map((entry) => entry.file).sort(), expected.sort());
    assert.ok(
      report.exports.some((entry) => entry.file === "barrel.ts" && entry.symbol === "Flock"),
    );
  }
});

test(
  "signature callers narrow proven reads while file impact stays conservative",
  { skip: !compiled, timeout: 30000 },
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
    }
    for (const file of ["spy.test.ts", "doMock-stub.test.ts"]) {
      assert.ok(
        plan.selected_tests.some((t) => t.test_file === file),
        file,
      );
    }
    assert.ok(
      !plan.selected_tests.some((t) => t.test_file === "mock-stub.test.ts"),
      "mock-stub.test.ts should be excluded by full hoisted vi.mock boundary",
    );
  },
);
