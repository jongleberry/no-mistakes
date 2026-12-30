const {
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
  repositoryRoot,
  assertFixturesCompile,
} = require("./context");

test("generated catalog declarations type extensions, collation, key definitions and INCLUDE columns", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(types, /implicitVarcharToIntegerCast\?: boolean;/);
  assert.match(types, /varcharComparisonCompetitors\?: string\[\];/);
  assert.match(types, /varcharOperators\?: Record<string, string>;/);
  assert.match(types, /visibleVarcharComparison\?: boolean;/);
  assert.match(types, /  extensions\?: Record<string, PostgresCatalogExtension>;/);
  assert.match(
    types,
    /export interface PostgresCatalogExtension \{[^}]*schema: string;[^}]*version: string;/,
  );
  assert.match(types, /export interface PostgresCatalogColumn \{[^}]*collation\?: string \| null;/);
  assert.match(
    types,
    /export interface PostgresCatalogIndex \{[^}]*includedColumns\?: string\[\];/,
  );
  assert.match(types, /primaryKey: \{ columns: string\[\]; definition\?: string \} \| null;/);
  assert.match(
    types,
    /export interface PostgresCatalogUniqueConstraint \{[^}]*columns: string\[\];/,
  );
  assert.match(
    types,
    /export interface PostgresCompleteCatalogUniqueConstraint extends PostgresCatalogUniqueConstraint \{[^}]*definition\?: string;/,
  );
  assert.match(types, /export interface PostgresCatalogForeignKey \{[^}]*deferrable\?: boolean;/);
  assert.match(types, /export interface PostgresCatalogForeignKey \{[^}]*definition\?: string;/);
  assert.match(types, /  identity\?: "a" \| "d" \| null;/);
  assert.match(types, /  comment\?: string \| null;/);
  assert.match(types, /  physicalPartition\?: \{/);
});

test("complete catalogs expose named row-security, policy detail, and unique constraint types", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(
    types,
    /export type PostgresCatalogPolicyCommand = "all" \| "select" \| "insert" \| "update" \| "delete";/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogPolicyDetails \{[^}]*roles: string\[\];[^}]*using: string \| null;[^}]*withCheck: string \| null;/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogRowSecurity \{[^}]*enabled: boolean;[^}]*forced: boolean;[^}]*policies: Record<string, PostgresCatalogPolicyCommand>;[^}]*policyDetails\?: Record<string, PostgresCatalogPolicyDetails>;/,
  );
  const ordering = types.match(/export interface PostgresCatalogTable \{[\s\S]*?\n\}/)?.[0];
  const complete = types.match(/export interface PostgresCompleteCatalogTable[\s\S]*?\n\}/)?.[0];
  assert.ok(ordering);
  assert.ok(complete);
  assert.doesNotMatch(ordering, /rowSecurity/);
  assert.match(ordering, /uniqueConstraints: Record<string, PostgresCatalogUniqueConstraint>;/);
  assert.match(
    complete,
    /uniqueConstraints: Record<string, PostgresCompleteCatalogUniqueConstraint>;/,
  );
  assert.match(complete, /rowSecurity\?: PostgresCatalogRowSecurity;/);
});

test("complete and ordering catalog fact types compile from the public package root", () => {
  assertFixturesCompile(
    [
      join(repositoryRoot, "fixtures/node-api/postgres-catalog-facts-types/catalog-facts.ts"),
      join(repositoryRoot, "fixtures/node-api/postgres-catalog-facts-types/catalog-sparse.ts"),
    ],
    (ts) => ({
      strict: true,
      skipLibCheck: true,
      noEmit: true,
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      baseUrl: repositoryRoot,
      paths: { "no-mistakes": ["packages/no-mistakes/index.d.ts"] },
      ignoreDeprecations: "6.0",
      types: [],
    }),
  );
});

test("generatePostgresCatalog Markdown options return a string", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  const index = readFileSync(join(packageRoot, "index-ci-infra.d.ts"), "utf8");
  assert.match(types, /format\?: "json";/);
  assert.match(
    types,
    /export interface PostgresCatalogMarkdownOptions extends Omit<PostgresCatalogOptions, "format"> \{\n  format: "markdown";/,
  );
  assert.match(
    index,
    /WithInvocationOptions<PostgresCatalogMarkdownOptions>,\n\): Promise<string>;/,
  );
  assert.match(
    index,
    /WithInvocationOptions<PostgresCatalogOptions \| PostgresCatalogMarkdownOptions>,\n\): Promise<WithInvocationResult<PostgresCatalog> \| string>;/,
  );
  const diagnostics = readFileSync(join(packageRoot, "diagnostics-collector.d.ts"), "utf8");
  assert.match(
    diagnostics,
    /"generatePostgresCatalog",\n  options: Api.WithInvocationOptions<Api.PostgresCatalogMarkdownOptions>,\n\): Promise<DiagnosticsResult<string>>;/,
  );
});
