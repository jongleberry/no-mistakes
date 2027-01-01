const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = resolve(
  __dirname,
  "../../../test-cases/codebase-analysis/workspace-resolve-check/fixture",
);
const normalize = (path) => path.replaceAll("\\", "/");

test(
  "compiled async workspace resolve-check agrees with canonical closure in CJS and ESM",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    for (const tsconfig of [undefined, "tsconfig.json"]) {
      const options = { root, tsconfig, file: "packages/app/entry.mts" };
      const promise = cjs.resolveCheck(options);
      assert.ok(promise instanceof Promise);
      const report = await promise;
      assert.deepEqual(await esm.resolveCheck(options), report);
      assert.equal(report.allResolve, false);
      const row = (specifier, kind = "static") =>
        report.imports.find((entry) => entry.specifier === specifier && entry.kind === kind);
      for (const [specifier, target] of [
        ["@fx/lib/target", "packages/lib/target.mts"],
        ["@fx/main", "packages/main/entry.mts"],
        ["@fx/lib/alias", "packages/app/alias.mts"],
        ["@fx/lib/alias-missing", "packages/lib/alias-missing.mts"],
        ["./relative.mjs", "packages/app/relative.mts"],
        ["#local", "packages/app/relative.mts"],
      ]) {
        assert.equal(row(specifier).status, "resolved");
        assert.equal(row(specifier).resolved, target);
      }
      assert.equal(row("@fx/lib/types.d", "type").resolved, "packages/lib/types.d.mts");
      for (const [specifier, kind] of [
        ["@fx/lib/missing", "static"],
        ["@fx/lib/missing-dynamic", "dynamic"],
        ["@fx/lib/types.d", "static"],
        ["@fx/closed/private", "static"],
        ["./missing.mjs", "static"],
        ["#missing", "static"],
      ]) {
        assert.equal(row(specifier, kind).status, "unresolved");
        assert.equal(row(specifier, kind).resolved, undefined);
      }
      for (const specifier of ["@fx/not-a-package", "third-party", "node:fs"])
        assert.equal(row(specifier).status, "external");
      for (const kind of ["require", "require-resolve"])
        assert.equal(row("@fx/lib/target", kind).resolved, "packages/lib/target.mts");
      assert.ok(report.imports.some((entry) => entry.computed && entry.status === "unresolved"));
      const batch = await cjs.resolveCheck({ root, tsconfig, files: [options.file] });
      assert.deepEqual(batch.results, [report]);
      assert.deepEqual(await esm.resolveCheck({ root, tsconfig, files: [options.file] }), batch);
      for (const api of [cjs, esm]) {
        const valid = await api.resolveCheck({ root, tsconfig, file: "packages/app/valid.mts" });
        assert.equal(valid.allResolve, true);
        const targets = [...new Set(valid.imports.map((entry) => entry.resolved))].sort();
        const dependencies = await api.dependencies({
          root,
          tsconfig,
          files: [valid.file],
          relationships: ["workspace"],
          depth: 10,
          projection: "paths",
        });
        assert.deepEqual(dependencies.files.map(normalize).sort(), targets);
        const aggregate = await api.analyzeProject({
          root,
          tsconfig,
          reports: [
            {
              type: "dependencies",
              id: "closure",
              files: [options.file],
              relationships: ["import-static", "import-dynamic", "import-type", "workspace"],
              depth: 10,
              projection: "paths",
            },
            { type: "resolveCheckDependencies", dependencyReportIds: ["closure"] },
          ],
        });
        const derived = aggregate.reports[1].result;
        assert.equal(derived.allResolve, false);
        assert.deepEqual(
          derived.results.find((entry) => entry.file === options.file),
          report,
        );
        assert.deepEqual(derived.unresolvedFiles, [options.file]);
      }
    }
  },
);

test(
  "compiled async resolver handles dot extends, base file precedence, and jsx type siblings",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const tsFixtures = resolve(__dirname, "../../../crates/no-mistakes/fixtures/ts-resolver");
    const codeFixtures = resolve(__dirname, "../../../test-cases/codebase-analysis");

    for (const fixtureName of [
      "extends-dot-with-sibling-json",
      "extends-dot-with-sibling-json-clean",
    ]) {
      const fixtureRoot = resolve(tsFixtures, fixtureName);
      for (const [file, tsconfig, expected] of [
        ["workspace/app/main.ts", undefined, "workspace/shared/parent.ts"],
        ["workspace/app/main.ts", "workspace/app/tsconfig.app.json", "workspace/shared/parent.ts"],
        ["workspace/self/main.ts", "workspace/self/tsconfig.app.json", "workspace/shared/self.ts"],
      ]) {
        const options = { root: fixtureRoot, file, tsconfig };
        const report = await cjs.resolveCheck(options);
        assert.deepEqual(await esm.resolveCheck(options), report);
        assert.equal(report.imports[0].resolved, expected);
      }
    }

    for (const fixtureName of ["base-file-before-directory", "explicit-base-file"]) {
      const fixtureRoot = resolve(tsFixtures, fixtureName);
      const resolved = await cjs.resolveCheck({ root: fixtureRoot, file: "app/main.ts" });
      assert.deepEqual(
        await esm.resolveCheck({ root: fixtureRoot, file: "app/main.ts" }),
        resolved,
      );
      assert.equal(resolved.imports[0].resolved, "shared/fruit.ts");
      const readers = await cjs.importers({ root: fixtureRoot, file: "shared/fruit.ts" });
      assert.deepEqual(readers.directImporters, ["app/main.ts"]);
      const unused = await cjs.importers({ root: fixtureRoot, file: "other/fruit.ts" });
      assert.deepEqual(unused.directImporters, []);
    }

    for (const [fixtureName, expected] of [
      ["jsx-type-tsx-sibling", "widget.tsx"],
      ["jsx-type-tsx-sibling-clean", "widget.jsx"],
    ]) {
      const fixtureRoot = resolve(codeFixtures, fixtureName, "fixture");
      const resolved = await cjs.resolveCheck({ root: fixtureRoot, file: "widget.test.ts" });
      assert.deepEqual(
        await esm.resolveCheck({ root: fixtureRoot, file: "widget.test.ts" }),
        resolved,
      );
      assert.equal(resolved.imports[0].resolved, expected);
      const readers = await cjs.importers({ root: fixtureRoot, file: expected });
      assert.deepEqual(readers.directImporters, ["widget.test.ts"]);
    }
  },
);

test(
  "a resolved paths alias shadows a workspace entry and a missing mapping falls back",
  { skip: !compiled },
  async () => {
    const { dependencies, dependents } = require("../index.js");
    const root = resolve(__dirname, "../../../fixtures/codebase-analysis/paths-workspace-shadow");
    for (const [file, expected] of [
      ["main.ts", "packages/leaf/src/index.ts"],
      ["fallback.ts", "packages/bud/index.js"],
    ]) {
      const result = await dependencies({ root, files: [file], depth: 1 });
      assert.deepEqual(
        result.files.map(({ path }) => normalize(path)),
        [expected],
      );
    }
    const reverse = await dependents({ root, files: ["packages/leaf/index.js"], depth: 1 });
    assert.deepEqual(reverse.files, []);
  },
);

for (const [framework, expected] of [
  ["jest", ["jest.test.ts"]],
  ["vitest", ["vitest.test.ts"]],
  [undefined, ["jest.test.ts", "vitest.test.ts"]],
]) {
  test(
    `tests plan ${framework ?? "without a framework"} retains the shadowed workspace entry`,
    { skip: !compiled },
    async () => {
      const { testsPlan } = require("../index.js");
      const root = resolve(__dirname, "../../../fixtures/codebase-analysis/paths-workspace-shadow");
      const plan = await testsPlan({
        fullSuiteThreshold: "off",
        root,
        framework,
        changedFiles: ["packages/leaf/index.js"],
      });
      assert.equal(plan.fallbackTriggered, false);
      assert.deepEqual(
        plan.selectedTests.map(({ testFile }) => normalize(testFile)).sort(),
        expected,
      );
    },
  );
}

test(
  "linked workspace closure agrees with resolveCheckDependencies",
  {
    skip: !compiled || process.platform === "win32",
  },
  async () => {
    const fs = require("node:fs");
    const api = require("../index.js");
    const project = fs.mkdtempSync(resolve(require("node:os").tmpdir(), "linked-closure-"));
    try {
      fs.cpSync(
        resolve(__dirname, "../../../test-cases/tests-plan-from-git-diff/linked-target/initial"),
        project,
        { recursive: true },
      );
      fs.symlinkSync("src", resolve(project, "folder"));
      const file = "folder.test.ts";
      const { reports } = await api.analyzeProject({
        root: project,
        reports: [
          {
            type: "dependencies",
            id: "closure",
            files: [file],
            relationships: ["import-static"],
            projection: "paths",
          },
          { type: "resolveCheckDependencies", dependencyReportIds: ["closure"] },
        ],
      });
      assert.ok(reports[0].result.files.includes("src/price.ts"));
      const report = reports[1].result.results.find((entry) => entry.file === file);
      assert.deepEqual(report.unresolved, []);
      assert.deepEqual(report, await api.resolveCheck({ root: project, file }));
    } finally {
      fs.rmSync(project, { recursive: true, force: true });
    }
  },
);

test(
  "compiled async resolve-check honors ambient module declarations in CJS, ESM, and analyzeProject",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const ambientRoot = resolve(
      __dirname,
      "../../../test-cases/codebase-analysis/resolve-check-ambient-subpaths/fixture",
    );
    const expected = [
      "canvas-kit/missing",
      "canvas-kit/augmented",
      "canvas-kit/aXbYc",
      "ledger-sdk/missing",
    ];
    const single = await cjs.resolveCheck({ root: ambientRoot, file: "app/index.ts" });
    assert.equal(single.allResolve, false);
    assert.deepEqual(single.unresolved, expected);
    assert.deepEqual(await esm.resolveCheck({ root: ambientRoot, file: "app/index.ts" }), single);
    const aggregate = await cjs.analyzeProject({
      root: ambientRoot,
      reports: [
        {
          type: "dependencies",
          id: "closure",
          files: ["app/index.ts"],
          relationships: ["import-static"],
          projection: "paths",
        },
        { type: "resolveCheckDependencies", dependencyReportIds: ["closure"] },
      ],
    });
    assert.deepEqual(aggregate.reports[1].result.results[0], single);
    const unreadable = await cjs.resolveCheck({
      root: ambientRoot,
      file: "app/index.ts",
      tsconfig: "tsconfig.unreadable.json",
    });
    assert.equal(unreadable.allResolve, true);
    assert.equal(unreadable.warnings?.[0]?.type, "ambient-declaration-incomplete");
    assert.equal(unreadable.warnings?.[0]?.file, "broken-types/invalid.d.ts");
  },
);
