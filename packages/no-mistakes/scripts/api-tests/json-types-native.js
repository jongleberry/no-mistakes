const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

test(
  "JSON type imports stay erased and select downstream tests",
  { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") },
  async () => {
    const api = require("../../index.js");
    const root = join(__dirname, "../../../../fixtures/napi/json-types");
    const readers = ["export.ts", "inline.ts", "json.ts", "namespace.ts"];
    for (const file of readers) {
      const options = { root, files: [file] };
      const typed = await api.dependencies({ ...options, relationships: ["import-type"] });
      assert.deepEqual(
        typed.files.map((row) => row.path),
        ["file.json"],
        file,
      );
      const runtime = await api.dependencies({
        ...options,
        relationships: ["import-static", "asset"],
      });
      assert.deepEqual(runtime.files, [], file);
    }
    for (const [tsconfig, enabled] of [
      ["off.json", false],
      ["implied.json", true],
      ["node16.json", false],
      ["nodenext.json", true],
    ]) {
      const result = await api.dependencies({ root, files: ["json.ts"], tsconfig });
      assert.deepEqual(
        result.files.map((row) => row.path),
        enabled ? ["file.json"] : [],
        tsconfig,
      );
    }
    for (const query of [api.dependents, api.related]) {
      const result = await query({ root, files: ["file.json"], depth: 1 });
      assert.deepEqual(
        result.files.map((row) => row.path),
        readers,
      );
    }
    for (const framework of ["vitest", "jest"]) {
      const plan = await api.testsPlan({
        fullSuiteThreshold: "off",
        root,
        framework,
        changedFiles: ["file.json"],
      });
      assert.equal(plan.fallbackTriggered, false);
      assert.deepEqual(
        plan.selectedTests.map((row) => row.testFile),
        ["read.test.ts"],
      );
    }
  },
);
