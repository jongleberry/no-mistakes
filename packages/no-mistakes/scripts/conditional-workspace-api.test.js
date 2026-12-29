const assert = require("node:assert/strict");
const { spawnSync } = require("node:child_process");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = resolve(
  __dirname,
  "../../../test-cases/codebase-analysis/conditional-workspace-imports/fixture",
);
const targets = [
  "packages/app/internal/target.mts",
  "packages/app/relative.mts",
  "packages/lib/target-a.mts",
  "packages/lib/target-b.mts",
];
const reverse = [
  "packages/app/conditional.mts",
  "packages/app/conditional.test.mts",
  "packages/app/sequential.mts",
  "packages/app/top-level.mts",
];
const files = ["conditional.mts", "conditional.test.mts", "sequential.mts", "top-level.mts"];
const relationshipSets = [
  ["import"],
  ["import-dynamic"],
  ["import", "workspace"],
  ["import-dynamic", "workspace"],
];
const paths = (report) =>
  report.files
    .map((file) => (typeof file === "string" ? file : file.path).replaceAll("\\", "/"))
    .sort();
const graphId = (file, relationships) => `graph:${file}:${relationships.join("+")}`;
// Independent graph queries share one request-scoped analysis per facade.
const reports = [
  ...files.flatMap((file) =>
    relationshipSets.map((relationships) => ({
      type: "dependencies",
      id: graphId(file, relationships),
      files: [`packages/app/${file}`],
      relationships,
    })),
  ),
  {
    type: "dependencies",
    id: "static",
    files: ["packages/app/static.mts"],
    relationships: ["import", "workspace"],
  },
  {
    type: "dependencies",
    id: "exact",
    files: ["packages/app/conditional.test.mts"],
    relationships: ["import-dynamic", "workspace"],
    depth: 10,
    projection: "paths",
  },
  {
    type: "dependents",
    id: "dependents",
    files: ["packages/lib/target-a.mts"],
    relationships: ["import-dynamic"],
  },
  {
    type: "related",
    id: "related",
    files: ["packages/lib/target-a.mts"],
    relationships: ["import-dynamic"],
  },
  {
    type: "dependencies",
    id: "type-dynamic",
    files: ["packages/app/type-only.mts"],
    relationships: ["import-dynamic"],
  },
  {
    type: "dependencies",
    id: "type-workspace",
    files: ["packages/app/type-only.mts"],
    relationships: ["workspace"],
  },
  {
    type: "resolveCheck",
    id: "computed-resolve",
    file: "packages/app/computed.mts",
  },
  {
    type: "dependencies",
    id: "computed-graph",
    files: ["packages/app/computed.mts"],
    relationships: ["import-dynamic", "workspace"],
  },
];
const prepared = new Map();
let analyzeProjectCalls = 0;
function preparedReports(facade) {
  if (!prepared.has(facade)) {
    const promise = (async () => {
      const api = facade === "cjs" ? require("../index.js") : await import("../index.mjs");
      analyzeProjectCalls += 1;
      const pending = api.analyzeProject({
        root,
        tsconfig: "tsconfig.json",
        reports,
      });
      assert.ok(pending instanceof Promise);
      const report = await pending;
      assert.equal(report.reports.length, reports.length);
      return new Map(report.reports.map(({ id, result }) => [id, result]));
    })();
    prepared.set(facade, promise);
  }
  return prepared.get(facade);
}
async function facadeResult(id) {
  const cjsPending = preparedReports("cjs");
  assert.ok(cjsPending instanceof Promise);
  const report = (await cjsPending).get(id);
  const esmPending = preparedReports("esm");
  assert.ok(esmPending instanceof Promise);
  assert.deepEqual((await esmPending).get(id), report, id);
  return report;
}

for (const file of files) {
  for (const relationships of relationshipSets) {
    const id = graphId(file, relationships);
    test(
      `compiled CJS and ESM preserve conditional workspace imports across graph projections: ${file} ${relationships.join("+")}`,
      { skip: !compiled },
      async () => {
        const report = await facadeResult(id);
        assert.deepEqual(paths(report), targets, id);
        const library = report.files.find(
          (entry) => entry.path.replaceAll("\\", "/") === "packages/lib/target-a.mts",
        );
        assert.ok(
          library.via.includes(
            file === "top-level.mts" ? "dynamic-import" : "conditional-dynamic-import",
          ),
        );
      },
    );
  }
}

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: static",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("static")), targets);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: exact",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("exact")), targets);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: dependents",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("dependents")), reverse);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: related",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("related")), reverse);
  },
);

test(
  "compiled CJS and ESM related calls return reverse imports without logging",
  { skip: !compiled },
  () => {
    const fixture = resolve(__dirname, "../../../fixtures/napi/related-alias/invoke.mjs");
    const cwd = resolve(__dirname, "../../../test-cases/codebase-analysis/simple/fixture");
    const child = spawnSync(process.execPath, [fixture], {
      cwd,
      // Use the invocation lock's process-isolation mode inside the test child.
      env: {
        ...process.env,
        "CARGO_BIN_EXE_no-mistakes": process.env.NO_MISTAKES_TEST_CLI_PATH ?? "",
      },
      encoding: "utf8",
      timeout: 20_000,
    });
    assert.equal(child.error, undefined);
    assert.equal(child.status, 0, child.stderr);
    assert.equal(child.stderr, "");
    assert.equal(
      child.stdout,
      JSON.stringify([
        ["a.mts", "b.mts"],
        ["a.mts", "b.mts"],
      ]),
    );
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: type-dynamic",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("type-dynamic")), []);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: type-workspace",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("type-workspace")), ["packages/lib/type-target.mts"]);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: computed-resolve",
  { skip: !compiled },
  async () => {
    const computed = await facadeResult("computed-resolve");
    assert.equal(computed.allResolve, false);
    assert.equal(computed.imports.length, 2);
    assert.ok(computed.imports.every((entry) => entry.computed && entry.status === "unresolved"));
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: computed-graph",
  { skip: !compiled },
  async () => {
    assert.deepEqual(paths(await facadeResult("computed-graph")), []);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: prepared report parity",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const options = {
      root,
      files: ["packages/app/conditional.test.mts"],
      relationships: ["import-dynamic", "workspace"],
      tsconfig: "tsconfig.json",
      depth: 10,
      projection: "paths",
    };
    const pending = cjs.dependencies(options);
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(paths(report), paths(await facadeResult("exact")));
    const esmPending = esm.dependencies(options);
    assert.ok(esmPending instanceof Promise);
    assert.deepEqual(await esmPending, report);
  },
);

test(
  "compiled CJS and ESM preserve conditional workspace imports across graph projections: one prepared analysis per facade",
  { skip: !compiled },
  async () => {
    await facadeResult("static");
    assert.equal(analyzeProjectCalls, 2);
  },
);

const savedFixture = (name) =>
  resolve(__dirname, "../../../test-cases/codebase-analysis", name, "fixture");
const via = (report, file) =>
  report.files.find((entry) => entry.path.replaceAll("\\", "/") === file)?.via;

test(
  "compiled CJS and ESM report literal require and module URL edges",
  { skip: !compiled },
  async () => {
    for (const api of [require("../index.js"), await import("../index.mjs")]) {
      const root = savedFixture("literal-require-scopes");
      const prices = await api.dependents({ root, files: ["src/price.js"] });
      assert.deepEqual(via(prices, "src/exports-member.js"), ["conditional-require"]);
      assert.deepEqual(via(prices, "src/top-level.js"), ["require"]);
      const worker = await api.dependents({
        root: savedFixture("module-url-references"),
        files: ["src/resize.worker.ts"],
      });
      assert.deepEqual(via(worker, "src/worker.ts"), ["resource"]);
    }
  },
);

test(
  "compiled resolveCheck has the same URL rows alone and in analyzeProject",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = savedFixture("module-url-references");
    for (const [file, status, allResolve] of [
      ["src/worker.ts", "resolved", true],
      ["src/missing-asset.ts", "unknown", true],
      ["src/missing-worker.ts", "unresolved", false],
    ]) {
      const alone = await api.resolveCheck({ root, file });
      assert.deepEqual(
        alone.imports.map((row) => [row.kind, row.status]),
        [["url", status]],
      );
      assert.equal(alone.allResolve, allResolve);
      const prepared = await api.analyzeProject({
        root,
        reports: [{ type: "resolveCheck", id: "check", file }],
      });
      assert.deepEqual(prepared.reports[0].result, alone);
    }
  },
);

test(
  "a workspace index.js is a fallback after main and cannot open a hidden root",
  { skip: !compiled },
  async () => {
    const { dependencies } = require("../index.js");
    const root = resolve(__dirname, "../../../fixtures/codebase-analysis/workspace-index-js");
    const query = (file) => dependencies({ root, files: [file], depth: 1 });
    const result = await query("main.ts");
    assert.deepEqual(result.files.map(({ path }) => path.replaceAll("\\", "/")).sort(), [
      "packages/cedar/index.js",
      "packages/oak/start.js",
    ]);
    const blocked = await query("blocked.ts");
    assert.deepEqual(
      blocked.files.filter(({ path }) => path),
      [],
    );
  },
);

test(
  "relative directory imports resolve package.json main before index across CJS and ESM",
  { skip: !compiled },
  async () => {
    const root = resolve(__dirname, "../../../fixtures/codebase-analysis/relative-directory-main");
    const norm = (path) => path.replaceAll("\\", "/");
    for (const api of [require("../index.js"), await import("../index.mjs")]) {
      const deps = await api.dependencies({ root, files: ["main.ts"], depth: 1 });
      assert.deepEqual(deps.files.map(({ path }) => norm(path)).sort(), [
        "folder/main.js",
        "lib/inner.js",
        "lib/main.js",
      ]);
      const rev = await api.dependents({ root, files: ["lib/main.js"], depth: 1 });
      assert.deepEqual(rev.files.map(({ path }) => norm(path)).sort(), ["main.test.ts", "main.ts"]);
      const checked = await api.resolveCheck({ root, file: "cases.ts" });
      assert.equal(checked.allResolve, true);
      const bySpec = Object.fromEntries(
        checked.imports.map((row) => [row.specifier, row.resolved]),
      );
      assert.equal(bySpec["./fallback"], "fallback/index.js");
      assert.equal(bySpec["./unchanged"], "unchanged.ts");
      assert.equal(bySpec["./unchanged/"], "unchanged/ignored.js");
      assert.equal(bySpec["./exports-only"], "exports-only/index.js");
      const plan = await api.testsPlan({
        fullSuiteThreshold: "off",
        root,
        framework: "vitest",
        changedFiles: ["lib/inner.js"],
      });
      assert.deepEqual(plan.selectedTests.map((entry) => norm(entry.testFile)).sort(), [
        "main.test.ts",
      ]);
    }
  },
);
