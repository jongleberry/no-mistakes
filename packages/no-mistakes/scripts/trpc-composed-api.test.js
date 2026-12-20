const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

test(
  "async dependencies resolves composed tRPC calls to defining modules",
  { skip: !process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node") },
  async () => {
    const api = require("../index.js");
    const root = join(__dirname, "../../../test-cases/codebase-analysis/trpc-composed/fixture");
    const pending = api.dependencies({ root, files: ["src/client.ts"], relationships: ["trpc"] });
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(
      report.files.map(({ routerFile, procedure, path }) => [routerFile ?? path, procedure]),
      [
        ["src/branch.ts", "market.fruit.list"],
        ["src/branch.ts", "market.fruit.plant"],
        ["src/branch.ts", "market.fruit.watch"],
        ["src/router.ts", "health"],
        ["src/branch.ts", undefined],
        ["src/router.ts", undefined],
      ],
    );
  },
);
