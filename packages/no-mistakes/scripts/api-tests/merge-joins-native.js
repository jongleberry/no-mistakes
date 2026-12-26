const { assert, test } = require("./context");
const { compiled, assertSqlRelationsParity } = require("./sql-relations-parity");

test(
  "MERGE reads both joined inputs and reports malformed joins",
  { skip: !compiled },
  async () => {
    const report = await assertSqlRelationsParity("merge-joins");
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
