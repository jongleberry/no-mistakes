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

test("dead export reasons are named and optional", () => {
  const source = readFileSync(join(packageRoot, "query-types.d.ts"), "utf8");
  assert.match(source, /export type DeadExportReason =/);
  for (const reason of [
    "vscode-extension",
    "wxt-background",
    "next-page",
    "next-config",
    "next-route",
    "sveltekit-route",
    "astro-endpoint",
    "astro-content",
    "vite-config",
    "vitest-config",
    "angular-file-replacement",
    "angular-server",
    "go-interface",
    "go-test",
    "csharp-extension",
  ]) {
    assert.match(source, new RegExp(`\\| "${reason}"`));
  }
  assert.match(source, /reason\?: DeadExportReason;/);
  assert.match(source, /additionalReasons\?: DeadExportReason\[\];/);
});
