const assert = require("node:assert/strict");
const test = globalThis.test || require("node:test").test;
const { resolve } = require("node:path");

test(
  "a resolved paths alias shadows a workspace entry and a missing mapping falls back",
  { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") },
  async () => {
    const { dependencies, dependents } = require("../index.js");
    const root = resolve(__dirname, "../../../fixtures/codebase-analysis/paths-workspace-shadow");
    for (const [file, expected] of [
      ["main.ts", "packages/leaf/src/index.ts"],
      ["fallback.ts", "packages/bud/index.js"],
    ]) {
      const result = await dependencies({ root, files: [file], depth: 1 });
      assert.deepEqual(
        result.files.map(({ path }) => path.replaceAll("\\", "/")),
        [expected],
      );
    }
    const reverse = await dependents({ root, files: ["packages/leaf/index.js"], depth: 1 });
    assert.deepEqual(reverse.files, []);
  },
);
