const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
test(
  "COLLATION FOR retains the view write and reports an incomplete expression",
  { skip: !compiled },
  async () => {
    const { sqlRelations } = require("../index.js");
    const report = await sqlRelations({
      root: join(__dirname, "../../../fixtures/sql-relations/view-collation"),
      files: ["query.ts"],
      importSpecifier: "@example/db",
    });
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 2, relation: "iris_labels", access: "write" },
      { file: "query.ts", line: 3, relation: "iris_bad", access: "write" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 3, reason: "unparsed-template" },
    ]);
  },
);
