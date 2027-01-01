const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const folder = resolve(__dirname, "../../../../test-cases/codebase-analysis/jsdoc-imports");

const paths = (rows, key) => rows.map((row) => row[key].replaceAll("\\", "/")).sort();
const jsdocDiags = (report) =>
  report.diagnostics
    .filter((d) => d.kind === "jsdoc-import")
    .map((d) => d.file.replaceAll("\\", "/"))
    .sort();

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

test("compiled JSDoc gaps leave type results partial and scoped", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "gaps");
  const file = "types.ts";
  const forward = await api.dependencies({
    root,
    files: ["missing.js"],
    relationships: ["import-type"],
  });
  assert.deepEqual(jsdocDiags(forward), ["missing.js"]);
  const dead = await api.deadExports({ root, file });
  assert.equal(dead.partial, true);
  assert.deepEqual(
    dead.incompleteFiles.map(({ file, reason }) => [file, reason]),
    [
      ["custom_tag.js", "jsdoc-import"],
      ["unsupported.jsx", "jsdoc-import"],
      ["wrong_ext.js", "jsdoc-import"],
    ],
  );
  const unsupported = dead.incompleteFiles.find((e) => e.file === "unsupported.jsx");
  assert.match(unsupported.message, /import\(path\)\.Entry/);
  assert.doesNotMatch(unsupported.message, /type T =/);
  const imp = await api.importers({ root, file });
  const impTests = await api.importers({ root, file, tests: true });
  assert.deepEqual(impTests.incompleteFiles, imp.incompleteFiles);
  const report = await api.dependents({ root, files: [file], relationships: ["import-type"] });
  assert.deepEqual(jsdocDiags(report), ["custom_tag.js", "unsupported.jsx", "wrong_ext.js"]);
  const runtime = await api.dependents({ root, files: [file], relationships: ["import-static"] });
  assert.deepEqual(jsdocDiags(runtime), []);
});

test(
  "compiled JSDoc forms preserve check and add compiler-only resolveCheck rows",
  { skip: !compiled },
  async () => {
    const api = require("../../index.js");
    const withRoot = resolve(folder, "forms/with-comments");
    const withoutRoot = resolve(folder, "forms/without-comments");
    const files = ["packages/pkg-a/forms.js", "packages/pkg-a/stale.js"];
    const [checkWith, checkWithout, batchWith, rcWith, rcWithout] = await Promise.all([
      api.check({ root: withRoot, config: ".no-mistakes.yml" }),
      api.check({ root: withoutRoot, config: ".no-mistakes.yml" }),
      api.analyzeProject({
        root: withRoot,
        reports: [
          { type: "check", config: ".no-mistakes.yml" },
          { type: "dependents", files: ["packages/pkg-b/shared.ts"] },
        ],
      }),
      api.resolveCheck({ root: withRoot, files }),
      api.resolveCheck({ root: withoutRoot, files }),
    ]);
    assert.deepEqual(checkWith.rules, checkWithout.rules);
    assert.deepEqual(checkWith.advisories, checkWithout.advisories);
    assert.deepEqual(checkWith.incomplete, checkWithout.incomplete);
    const batchCheck = batchWith.reports[0].result;
    assert.deepEqual(batchCheck.rules, checkWithout.rules);
    assert.deepEqual(batchCheck.advisories, checkWithout.advisories);
    assert.deepEqual(batchCheck.incomplete, checkWithout.incomplete);
    assert.equal(rcWithout.allResolve, true);
    assert.equal(rcWith.allResolve, false);
    for (const result of rcWith.results) {
      const original = rcWithout.results.find((row) => row.file === result.file);
      assert.deepEqual(
        result.imports.filter((row) => row.kind !== "type"),
        original.imports,
      );
      const types = result.imports.filter((row) => row.kind === "type");
      assert.ok(types.length > 0);
      for (const row of types) {
        assert.equal(row.runtimeTarget, undefined);
        if (row.status === "resolved") assert.equal(row.compilerTarget, row.resolved);
      }
    }
    const stale = rcWith.results.find((row) => row.file.endsWith("stale.js"));
    assert.deepEqual(stale.unresolved, ["./gone.js"]);
  },
);

test("compiled analyzeProject preserves JSDoc seed diagnostics", { skip: !compiled }, async () => {
  const api = require("../../index.js");
  const root = resolve(folder, "seed-diagnostics");
  const cases = [
    { files: ["root-missing.js"], expected: ["root-missing.js"] },
    { files: ["root-dep.js"], depth: 1, expected: [] },
    { files: ["root-dep.js"], depth: 2, expected: ["dep-missing.js"] },
    { files: ["root-dep.js"], expected: ["dep-missing.js"] },
  ];
  for (const { files, depth, expected } of cases) {
    const opts = {
      files,
      relationships: ["import-static", "import-type"],
      ...(depth ? { depth } : {}),
    };
    const [single, batch] = await Promise.all([
      api.dependencies({ root, ...opts }),
      api.analyzeProject({ root, reports: [{ type: "dependencies", ...opts }] }),
    ]);
    assert.deepEqual(jsdocDiags(single), expected, JSON.stringify(opts));
    assert.deepEqual(jsdocDiags(batch.reports[0].result), expected, JSON.stringify(opts));
  }
});
