const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("indexed predicates require a nonempty table list", () => {
  const types = readFileSync(join(packageRoot, "postgres-indexed-predicates-types.d.ts"), "utf8");
  const exports = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.match(types, /export interface PostgresIndexedPredicatesOptions/);
  assert.match(types, /tables: \[string, \.\.\.string\[\]\];/);
  assert.match(types, /schemaCatalogPath\?: string;/);
  assert.match(exports, /export type \* from "\.\/postgres-indexed-predicates-types"/);
});
