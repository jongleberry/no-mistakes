const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;

const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "MERGE reads both joined inputs and reports malformed joins",
  { skip: !compiled },
  async () => {
    const { sqlRelations } = require("../index.js");
    const report = await sqlRelations({
      root: join(__dirname, "../../../fixtures/sql-relations/merge-joins"),
      files: ["query.ts"],
      importSpecifier: "@example/db",
    });
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 3, relation: "iris_bins", access: "write" },
      { file: "query.ts", line: 3, relation: "iris_feed", access: "read" },
      { file: "query.ts", line: 3, relation: "iris_prices", access: "read" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 5, reason: "unparsed-template" },
    ]);
  },
);
