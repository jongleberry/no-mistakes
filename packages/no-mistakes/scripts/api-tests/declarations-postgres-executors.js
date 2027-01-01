require("./declarations-required-predicates");
const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("PostgreSQL executor syntax is named and shared by source and annotation options", () => {
  const source = readFileSync(join(packageRoot, "executed-postgres-sql-types.d.ts"), "utf8");
  const annotation = readFileSync(
    join(packageRoot, "postgres-query-annotation-types.d.ts"),
    "utf8",
  );
  assert.match(source, /export interface PostgresExecutorSyntax/);
  for (const field of [
    "taggedTemplates?: boolean;",
    "globalExecutors?: string[];",
    "rawQueryMethods?: string[];",
    "transactionMethods?: string[];",
  ])
    assert.ok(source.includes(field), field);
  for (const declaration of [source, annotation]) {
    assert.ok(declaration.includes("executorSyntax?: PostgresExecutorSyntax;"));
  }
});

test("held client options expose configured pool sources and methods", () => {
  const options = readFileSync(
    join(packageRoot, "postgres-held-client-imported-calls-types.d.ts"),
    "utf8",
  );
  for (const name of [
    "poolConstructors",
    "globalPools",
    "checkoutMethods",
    "transactionMethods",
    "rawQueryMethods",
  ])
    assert.ok(options.includes(`${name}?: string[];`), name);
  assert.match(options, /export interface PostgresHeldClientImportedCallsTransactionFactory \{/);
  assert.ok(
    options.includes("transactionFactories?: PostgresHeldClientImportedCallsTransactionFactory[];"),
  );
  assert.ok(options.includes("pool?: string;"));
  assert.ok(options.includes("endMethods?: string[];"));
  assert.ok(options.includes("rollbackOnDispose?: boolean;"));
  assert.ok(options.includes("clientProperty?: string;"));
});
