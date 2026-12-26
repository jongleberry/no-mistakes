const { assert, test } = require("./context");
const { compiled, assertSqlRelationsParity } = require("./sql-relations-parity");

test(
  "MERGE inserts defaults and reports incomplete actions",
  { skip: !compiled },
  async () => {
    const report = await assertSqlRelationsParity("merge-default");
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 3, relation: "iris_bins", access: "write" },
      { file: "query.ts", line: 3, relation: "iris_feed", access: "read" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 5, reason: "unparsed-template" },
    ]);
  },
);
