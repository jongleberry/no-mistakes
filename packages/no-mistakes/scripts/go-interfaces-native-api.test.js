const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const addonPath = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH;

test(
  "async Go dependents preserve method-set evidence and parse diagnostics",
  { skip: !addonPath?.endsWith(".node"), timeout: 20_000 },
  async () => {
    const api = require("../index.js");
    const root = join(__dirname, "../../..", "fixtures/lang-frontends/go-interfaces");
    const pending = api.dependents({
      root,
      files: ["app/contract/read.go"],
      relationships: ["go"],
      depth: 1,
    });
    assert.equal(typeof pending.then, "function");
    const report = await pending;
    assert.deepEqual(
      report.files.map((file) => file.path),
      ["app/ink/mark.go", "app/ink/pen.go"],
    );
    for (const file of report.files) {
      assert.ok(file.via.includes("go-implements"));
    }
    assert.equal(report.diagnostics[0].kind, "unanalyzable-go-source");
    assert.equal(report.diagnostics[0].file.replaceAll("\\", "/"), "app/controls/broken.go");
  },
);
