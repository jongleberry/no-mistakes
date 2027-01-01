const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("SQL relation declarations cover the call and the analyzeProject report", () => {
  assert.match(
    readFileSync(join(packageRoot, "analyze-project-types.d.ts"), "utf8"),
    /type: "sqlRelations"; id\?: string \} & Omit<SqlRelationsOptions, "root">/,
  );
  assert.match(
    readFileSync(join(packageRoot, "sql-relation-types.d.ts"), "utf8"),
    /options: WithInvocationOptions<SqlRelationsOptions>,\n\): Promise<WithInvocationResult<SqlRelationsResult>>;/,
  );
  const sqlRelationsTypes = readFileSync(join(packageRoot, "sql-relation-types.d.ts"), "utf8");
  assert.match(sqlRelationsTypes, /dynamicRelations\?: SqlDynamicRelation\[\];/);
  assert.match(
    sqlRelationsTypes,
    /export interface SqlDynamicRelation \{[^}]*memberPath: string;\s+access: "read" \| "write";/,
  );
  assert.match(
    sqlRelationsTypes,
    /reason: SqlRelationsUnresolvedReason;\s+[^}]*message\?: string;/,
  );
  assert.match(
    sqlRelationsTypes,
    /export interface SqlRelationsConstant \{[^}]*module: string;[^}]*name: string;/,
  );
  assert.match(
    sqlRelationsTypes,
    /sqlConstants\?: \[SqlRelationsConstant, \.\.\.SqlRelationsConstant\[\]\];/,
  );
  for (const field of [
    "sqlTags\\?:",
    "importSpecifier\\?:",
    "executorNames\\?:",
    "extraExecutorNames\\?:",
    "excludeExecutorNames\\?:",
    "executorFactoryNames\\?:",
    "executorTypeNames\\?:",
  ]) {
    assert.match(sqlRelationsTypes, new RegExp(`^  ${field}`, "m"));
  }
});

test("the reason union holds exactly the reasons the query emits", () => {
  const source = (path) => readFileSync(join(packageRoot, "../..", path), "utf8");
  const emitted = [
    ...source("crates/no-mistakes-postgres-engine/src/template_relations.rs").matchAll(
      /Self::\w+ => "([^"]+)"/g,
    ),
    ...source("crates/no-mistakes/src/codebase/queries/sql_relations/read.rs").matchAll(
      /(?:\("([^"]+)", (?:None|message)\)|reason: "([^"]+)")/g,
    ),
  ].map((match) => match[1] ?? match[2]);

  const declarations = readFileSync(join(packageRoot, "sql-relation-types.d.ts"), "utf8");
  const union = declarations.match(/type SqlRelationsUnresolvedReason =([^;]+);/)[1];
  const declared = [...union.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
  // The query may emit one reason from more than one place.
  assert.deepEqual([...new Set(emitted)].sort(), declared.sort());
});

test("SQL helper declarations expose the input index and appended output", () => {
  const types = readFileSync(join(packageRoot, "sql-relation-types.d.ts"), "utf8");
  assert.match(types, /export interface SqlIdentifierHelper \{[^}]*argumentIndex: number;/);
  assert.match(types, /sqlIdentifierHelpers\?: SqlIdentifierHelper\[\]/);
  const outputs = readFileSync(join(packageRoot, "executed-postgres-sql-types.d.ts"), "utf8");
  assert.match(outputs, /export type PostgresSqlOutputKind = [^;]*"appended"/);
});
