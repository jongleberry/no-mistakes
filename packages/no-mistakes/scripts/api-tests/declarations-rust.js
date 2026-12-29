const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("Rust symbol owners have exported candidate and reference types", () => {
  const impact = readFileSync(join(packageRoot, "signature-impact-types.d.ts"), "utf8");
  const queries = readFileSync(join(packageRoot, "query-types.d.ts"), "utf8");
  for (const types of [impact, queries]) {
    assert.ok(types.includes("ambiguous?: boolean;"));
    assert.match(types, /candidates\?: .*RustSymbolCandidate\[\];/);
  }
  assert.ok(impact.includes("references: RustSymbolReference[];"));
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \{ RustSymbolCandidate, RustSymbolReference \}/,
  );
});
