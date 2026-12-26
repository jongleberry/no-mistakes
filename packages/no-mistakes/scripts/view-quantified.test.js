const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
test(
  "Quantified VALUES retain view writes and report incomplete rows",
  { skip: !compiled },
  async () => {
    const { sqlRelations } = require("../index.js");
    const report = await sqlRelations({
      root: join(__dirname, "../../../fixtures/sql-relations/view-quantified"),
      files: ["query.ts"],
      importSpecifier: "@example/db",
    });
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 3, relation: "iris_rows", access: "write" },
      { file: "query.ts", line: 6, relation: "iris_rows", access: "write" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 8, reason: "unparsed-template" },
    ]);
  },
);
