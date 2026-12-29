const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("postgres-required-predicates exports named key match configuration", () => {
  const types = readFileSync(join(packageRoot, "postgres-required-predicates-types.d.ts"), "utf8");
  assert.match(
    types,
    /export interface PostgresRequiredMatch \{\s*sourceTable: string;\s*sourceColumn: string;\s*table: string;\s*column: string;\s*\}/,
  );
  assert.match(
    types,
    /export interface PostgresRequiredPredicatesOptions \{\s*requireMatches\?: PostgresRequiredMatch\[\];/,
  );
  assert.doesNotMatch(types, /sqlLiteralHelpers/);
  assert.doesNotMatch(types, /executorOptionProperties/);
  assert.ok(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8").includes(
      'export type * from "./postgres-required-predicates-types";',
    ),
  );
});
