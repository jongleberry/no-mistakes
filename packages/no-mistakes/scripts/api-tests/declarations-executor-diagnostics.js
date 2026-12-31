const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("executed SQL output conditions identify a boolean parameter declaration", () => {
  const declarations = readFileSync(join(packageRoot, "executed-postgres-sql-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface PostgresSqlOutput \{\s*condition\?: PostgresSqlOutputCondition;/,
  );
  assert.match(
    declarations,
    /export interface PostgresSqlOutputCondition \{\s*parameter: string;[^}]*declarationStart: number;\s*value: boolean;/,
  );
});

test("executor diagnostics preserve array defaults and export a named opt-in report", () => {
  const declarations = readFileSync(join(packageRoot, "executed-postgres-sql-types.d.ts"), "utf8");
  assert.match(declarations, /includeDiagnostics\?: Diagnostics;/);
  assert.match(
    declarations,
    /export interface UndeclaredExecutorTypeSummary \{\s*type: string;\s*module: string;\s*count: number;/,
  );
  assert.match(declarations, /export interface ExecutedPostgresSqlReport \{/);
  assert.match(declarations, /statements: ExecutedPostgresSql\[\];/);
  assert.match(declarations, /undeclaredExecutorTypes: UndeclaredExecutorTypeSummary\[\];/);
  assert.match(
    declarations,
    /export type UnresolvedExecutorReceiverSummary = UndeclaredExecutorTypeSummary;/,
  );
  assert.match(declarations, /unresolvedExecutorReceivers: UnresolvedExecutorReceiverSummary\[\];/);
  assert.match(
    declarations,
    /ExecutedPostgresSqlOptions<true> & \{ includeDiagnostics: true \},\s*\): Promise<ExecutedPostgresSqlReport>;/,
  );
  assert.match(
    declarations,
    /ExecutedPostgresSqlOptions<boolean>,\s*\): Promise<ExecutedPostgresSql\[\] \| ExecutedPostgresSqlReport>;/,
  );
});

test("check reports export unproven member query sites", () => {
  const declarations = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(
    declarations,
    /export interface UnprovenMemberQuerySite \{[\s\S]*?file: string;[\s\S]*?line: number;[\s\S]*?receiver: string;[\s\S]*?reason\?: string;\n}/,
  );
  assert.match(declarations, /unprovenMemberQuerySites\?: UnprovenMemberQuerySite\[\];/);
});

test("scoped PostgreSQL diagnostics use check report warnings", () => {
  const declarations = readFileSync(join(packageRoot, "check-report-types.d.ts"), "utf8");
  assert.match(declarations, /warnings: string\[\];/);
});
