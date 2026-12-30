// no-mistakes-disable-file test-correspondence: Exercises multiple compiled Rust queries through the public N-API entrypoint.
const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "missing local scripts warn in standalone and prepared queries",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(__dirname, "../../../test-cases/component-missing-local");
    const owners = ["Panel.astro", "Panel.svelte", "Panel.vue"];
    const file = "lib.ts";
    const reports = [
      { type: "dependents", files: [file] },
      { type: "deadExports", file },
      { type: "callSites", file, exportName: "usedByScript" },
      { type: "dependencies", files: ["entry.ts"] },
      { type: "dependencies", files: owners, relationships: ["import"] },
    ];
    const batch = await api.analyzeProject({ root, reports });
    for (const [index, { type, ...options }] of reports.entries()) {
      const direct = await api[type]({ root, ...options });
      for (const result of [direct, batch.reports[index].result]) {
        if (type === "deadExports" || type === "callSites") {
          assert.equal(result.partial, true);
          assert.deepEqual(
            result.incompleteFiles.map(({ file, reason }) => [file, reason]),
            owners.map((owner) => [owner, "component-resource-gap"]),
          );
        } else {
          assert.deepEqual(
            result.diagnostics.map(({ file, kind }) => [file, kind]),
            owners.map((owner) => [owner, "source-parse-error"]),
          );
          for (const diagnostic of result.diagnostics)
            assert.match(diagnostic.detail, /generated\.ts/);
        }
      }
    }
  },
);

test(
  "component scripts use visible targets and ignore browser scripts",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const root = join(__dirname, "../../../test-cases/component-script-resolution");
    const files = ["Alias.vue", "Linked.svelte", "Remote.vue", "Inline.vue", "Dynamic.astro"];
    const reverse = await api.deadExports({ root, file: "source/local.ts" });
    assert.equal(reverse.partial, false);
    for (const file of files) {
      const result = await api.dependencies({ root, files: [file], relationships: ["import"] });
      assert.deepEqual(result.diagnostics, []);
      for (const row of result.files) assert.deepEqual(row.roles, ["runtime"]);
      const local = file === "Alias.vue" || file === "Linked.svelte";
      assert.deepEqual(
        result.files.map((row) => row.path),
        local ? ["source/local.ts"] : [],
      );
    }
  },
);
