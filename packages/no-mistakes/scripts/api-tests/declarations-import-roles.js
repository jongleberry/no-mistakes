const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("resolveCheck and graph declarations export import target roles", () => {
  const queryDeclarations = readFileSync(join(packageRoot, "query-types.d.ts"), "utf8");
  const traversalDeclarations = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");

  assert.match(queryDeclarations, /compilerTarget\?: string \| null;/);
  assert.match(queryDeclarations, /runtimeTarget\?: string;/);
  assert.match(traversalDeclarations, /export type ImportRole = "compiler" \| "runtime";/);
  assert.match(traversalDeclarations, /roles\?: ImportRole\[\];/);
});
