const { assert, test } = require("./context");
const { compiled, assertSqlRelationsParity } = require("./sql-relations-parity");

test(
  "Quantified VALUES retain view writes and report incomplete rows",
  { skip: !compiled },
  async () => {
    const report = await assertSqlRelationsParity("view-quantified");
    assert.deepEqual(report.relations, [
      { file: "query.ts", line: 3, relation: "iris_rows", access: "write" },
      { file: "query.ts", line: 6, relation: "iris_rows", access: "write" },
    ]);
    assert.deepEqual(report.unresolved, [
      { file: "query.ts", line: 8, reason: "unparsed-template" },
    ]);
  },
);
