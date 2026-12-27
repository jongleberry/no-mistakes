const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { join } = require("node:path");

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const root = join(__dirname, "../../../test-cases/codebase-analysis/source-policy/fixture");

test("source skips retain imports and mark missing callers", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const options = { file: "helper.ts", exportName: "helper" };
  const result = await api.callSites({ root, ...options });
  assert.equal(result.partial, true);
  assert.deepEqual(
    result.callSites.map((site) => site.file),
    ["control.ts"],
  );
  assert.deepEqual(
    result.incompleteFiles.map((gap) => gap.file),
    ["app.min.js", "large.ts", "vendor/listed.ts"],
  );
  const batch = await api.analyzeProject({ root, reports: [{ type: "callSites", ...options }] });
  assert.deepEqual(batch.reports[0].result, result);
  const deps = await api.dependencies({ root, files: ["vendor.test.ts"] });
  assert.ok(deps.files.some((entry) => entry.path === "vendor/listed.ts"));
});

test(
  "the line sample skips packed JS and keeps generated declarations",
  { skip: !compiled },
  async () => {
    const api = require("../index.js");
    const { modules } = await api.analyzeTypeScriptModules({
      root: join(root, "../sample"),
      files: ["packed.js", "normal.js", "generated.d.ts"],
    });
    assert.equal(modules.length, 3);
    for (const module of modules) {
      assert.equal(module.complete, !module.fileName.endsWith("packed.js"));
    }
  },
);
