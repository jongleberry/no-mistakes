const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const folder = resolve(__dirname, "../../../../test-cases/codebase-analysis/symbol-importers");
const root = resolve(folder, "fixture");
// The CLI test reads the same expectations.
const expected = require(resolve(folder, "importers.json"));

const paths = (rows, key) => rows.map((row) => row[key].replaceAll("\\", "/")).sort();
const slashed = (files) => files.map((file) => file.replaceAll("\\", "/"));
const dependents = (symbol) => ({ type: "dependents", id: symbol, files: [symbol], depth: 1 });

test(
  "compiled dependents lists every importer that may use a symbol",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const pending = api.analyzeProject({ root, reports: Object.keys(expected).map(dependents) });
    assert.ok(pending instanceof Promise);
    for (const { id, result } of (await pending).reports) {
      assert.deepEqual(paths(result.files, "path"), [...expected[id]].sort(), id);
      const single = await api.dependents({ root, files: [id], depth: 1 });
      assert.deepEqual(single.files, result.files, id);
    }
  },
);

test("compiled exportsOf and deadExports count module loads", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const loads = resolve(folder, "../dead-exports-dynamic-import");
  const saved = require(resolve(loads, "expected.json"));
  const root = resolve(loads, "fixture");
  for (const [file, exports] of Object.entries(saved)) {
    const [listed, dead] = await Promise.all([
      api.exportsOf({ root, file }),
      api.deadExports({ root, file }),
    ]);
    assert.deepEqual(
      Object.fromEntries(listed.exports.map((row) => [row.name, slashed(row.importers)])),
      exports,
      file,
    );
    for (const { name, referenced } of dead.results) {
      assert.equal(referenced, exports[name].length > 0, `${file}#${name}`);
    }
  }
  // A partial mock still runs the real code, so a symbol plan keeps its test.
  const entrypoints = ["src/rates.ts#parse"];
  const plan = await api.testsPlan({ root, entrypoints, includeSymbols: true });
  assert.deepEqual(paths(plan.selectedTests, "testFile"), [
    "src/rates-jest.test.ts",
    "src/rates-vitest.test.ts",
  ]);
});

test(
  "compiled flow leaves out may-read edges in a graph shared with symbol dependents",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const saved = require(resolve(folder, "flow.json"));
    const symbols = { type: "dependents", files: ["src/price.ts#price"], includeSymbols: true };
    const flows = saved.map(({ target }) => {
      return { type: "flow", id: target, target, direction: "both", depth: 1 };
    });
    const { reports } = await api.analyzeProject({ root, reports: [symbols, ...flows] });
    const flow = reports.filter((report) => report.type === "flow");
    assert.deepEqual(
      flow.map(({ id, result }) => [id, result.edges]),
      saved.map(({ target, edges }) => [target, edges]),
    );
  },
);

test(
  "compiled signature impact and test plans reach the same importers",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const [report, plan] = await Promise.all([
      api.symbols({ root, files: ["src/price.ts"], symbol: "price", mode: "signature-impact" }),
      api.testsPlan({
        fullSuiteThreshold: "off",
        root,
        entrypoints: ["src/price.ts#price"],
        includeSymbols: true,
      }),
    ]);
    const callers = paths(report.productionCallers, "file");
    for (const file of ["src/dynamic/then.ts", "src/dynamic/whole.ts", "src/require/direct.cjs"]) {
      assert.ok(callers.includes(file), file);
    }
    assert.ok(!callers.includes("src/dynamic/then-other.ts"));
    const tests = paths(plan.selectedTests, "testFile");
    for (const file of ["tests/namespace.test.ts", "tests/then.test.ts", "tests/whole.test.ts"]) {
      assert.ok(tests.includes(file), file);
    }
    assert.ok(!tests.includes("tests/then-other.test.ts"));
  },
);

test("compiled signature impact separates additional imports", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "../signature-affected-imports/fixture");
  const options = { files: ["palette.ts"], symbol: "Hue", mode: "signature-impact" };
  const report = await api.symbols({ root, profile: "ci", ...options });
  assert.deepEqual(report.affectedImports, ["legend.ts", "unused.test.ts"]);
  const batch = await api.analyzeProject({
    root,
    profile: "ci",
    reports: [{ type: "symbols", ...options }],
  });
  assert.deepEqual(batch.reports[0].result, report);
});

test("an unused namespace import reads no exports", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(
    __dirname,
    "../../../../test-cases/codebase-analysis/tests-impact-symbol/fixture/kestrel",
  );
  for (const symbol of ["Wren", "Finch"]) {
    const report = await api.symbols({
      root,
      files: ["nest.ts"],
      mode: "signature-impact",
      symbol,
    });
    const expected = ["index.ts", "pass.ts", "spread.ts", "whole.ts"];
    if (symbol === "Finch") expected.push("read.ts");
    assert.deepEqual(report.productionCallers.map((entry) => entry.file).sort(), expected.sort());
    assert.ok(
      report.exports.some((entry) => entry.file === "barrel.ts" && entry.symbol === "Flock"),
    );
  }
});

test("compiled JSDoc imports retain only the referenced type", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "../jsdoc-imports/fixture");
  const file = "ledger.ts";
  const options = { root, files: [file], depth: 1 };
  const expected = ["inline.cjs", "named.js"];
  for (const target of [file, file + "#Credit"]) {
    const report = await api.dependents({ ...options, files: [target] });
    assert.deepEqual(paths(report.files, "path"), expected);
    assert.deepEqual(report.diagnostics, []);
  }
  const typed = await api.dependents({ ...options, relationships: ["import-type"] });
  assert.deepEqual(paths(typed.files, "path"), expected);
  const runtime = await api.dependents({
    ...options,
    relationships: ["import-static", "import-dynamic", "import-require"],
  });
  assert.deepEqual(runtime.files, []);
  const dead = await api.deadExports({ root, file });
  assert.equal(dead.partial, false);
  assert.deepEqual(dead.results, [
    { name: "Credit", referenced: true, importerCount: 2 },
    { name: "Dormant", referenced: false, importerCount: 0 },
  ]);
});

test("compiled JSDoc gaps leave type results partial", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "../jsdoc-imports/gaps");
  const file = "types.ts";
  const forward = await api.dependencies({
    root,
    files: ["missing.js"],
    relationships: ["import-type"],
  });
  assert.deepEqual(
    forward.diagnostics.map(({ kind }) => kind),
    ["jsdoc-import"],
  );
  const dead = await api.deadExports({ root, file });
  assert.equal(dead.partial, true);
  assert.deepEqual(
    dead.incompleteFiles.map(({ file, reason }) => [file, reason]),
    [
      ["missing.js", "jsdoc-import"],
      ["unsupported.jsx", "jsdoc-import"],
    ],
  );
  const report = await api.dependents({ root, files: [file], relationships: ["import-type"] });
  assert.deepEqual(
    report.diagnostics.map(({ kind }) => kind),
    ["jsdoc-import", "jsdoc-import"],
  );
  const runtime = await api.dependents({ root, files: [file], relationships: ["import-static"] });
  assert.deepEqual(runtime.diagnostics, []);
});

test(
  "compiled retained exports agree in direct and prepared reports",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const base = resolve(__dirname, "../../../../fixtures/retained-exports");
    for (const [project, file, name, reason, importerCount, uncertain] of require(
      resolve(base, "cases.json"),
    )) {
      const root = resolve(base, project);
      const options = { file, names: [name] };
      const direct = await api.deadExports({ root, ...options });
      const batch = await api.analyzeProject({
        root,
        reports: [{ type: "deadExports", ...options }],
      });
      assert.deepEqual(batch.reports[0].result.results, direct.results);
      assert.equal(direct.anyDead, !reason);
      assert.deepEqual(direct.results, [
        {
          name,
          importerCount,
          referenced: importerCount > 0,
          ...(reason && { reason }),
          ...(uncertain && { uncertain }),
        },
      ]);
    }
  },
);
