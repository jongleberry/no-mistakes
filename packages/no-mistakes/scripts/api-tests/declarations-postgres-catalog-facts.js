const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("generated catalog declarations type extensions, collation, key definitions and INCLUDE columns", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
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
  assert.match(types, /export interface PostgresCatalogForeignKey \{[^}]*definition\?: string;/);
});

test("complete catalogs expose named row-security and policy command types", () => {
  const types = readFileSync(join(packageRoot, "postgres-catalog-types.d.ts"), "utf8");
  assert.match(
    types,
    /export type PostgresCatalogPolicyCommand = "all" \| "select" \| "insert" \| "update" \| "delete";/,
  );
  assert.match(
    types,
    /export interface PostgresCatalogRowSecurity \{[^}]*enabled: boolean;[^}]*forced: boolean;[^}]*policies: Record<string, PostgresCatalogPolicyCommand>;/,
  );
  const ordering = types.match(/export interface PostgresCatalogTable \{[\s\S]*?\n\}/)?.[0];
  const complete = types.match(/export interface PostgresCompleteCatalogTable [\s\S]*?\n\}/)?.[0];
  assert.ok(ordering);
  assert.doesNotMatch(ordering, /rowSecurity/);
  assert.match(complete, /rowSecurity\?: PostgresCatalogRowSecurity;/);
});
