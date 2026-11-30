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
