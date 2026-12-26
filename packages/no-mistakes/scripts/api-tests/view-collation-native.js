const { assert, test } = require("./context");
const { compiled, assertSqlRelationsParity } = require("./sql-relations-parity");

test(
  "COLLATION FOR retains the view write and reports an incomplete expression",
  { skip: !compiled },
  async () => {
    const report = await assertSqlRelationsParity("view-collation");
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 2, relation: "iris_labels", access: "write" },
      { file: "query.ts", line: 3, relation: "iris_bad", access: "write" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 3, reason: "unparsed-template" },
    ]);
  },
);
