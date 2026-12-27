const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("TypeScript literal sets expose exclusions and uncertainty policy", () => {
  const types = readFileSync(join(packageRoot, "finite-set-types.d.ts"), "utf8");
  assert.match(types, /export interface TypeScriptLiteralSet \{[^}]*property\?: string;/);
  assert.match(
    types,
    /export interface TypeScriptLiteralSetOptions \{[^}]*unanalyzable\?: Unanalyzable;/,
  );
  assert.match(types, /export interface TypeScriptLiteralSet \{[^}]*excludeValues\?: string\[\];/);
});
