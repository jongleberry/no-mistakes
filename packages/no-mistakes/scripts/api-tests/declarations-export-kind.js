const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("ExportKind covers every symbols filter", () => {
  const source = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  const union = source.match(/export type ExportKind =([^;]+);/)[1];
  assert.deepEqual(
    [...union.matchAll(/"([^"]+)"/g)].map((match) => match[1]),
    [
      "function",
      "class",
      "const",
      "let",
      "var",
      "type",
      "interface",
      "enum",
      "default",
      "re-export",
      "struct",
      "module",
      "macro",
      "property",
      "delegate",
    ],
  );
});
