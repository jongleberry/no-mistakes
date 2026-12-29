const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const folder = resolve(__dirname, "../../../../test-cases/codebase-analysis/jsdoc-imports");

const paths = (rows, key) => rows.map((row) => row[key].replaceAll("\\", "/")).sort();

test("compiled JSDoc imports retain only the referenced type", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "fixture");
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
  const root = resolve(folder, "gaps");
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
