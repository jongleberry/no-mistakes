const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("dead export reasons are named and optional", () => {
  const source = readFileSync(join(packageRoot, "query-types.d.ts"), "utf8");
  assert.match(source, /export type DeadExportReason =/);
  for (const reason of [
    "vscode-extension",
    "wxt-background",
    "next-page",
    "next-config",
    "next-route",
    "next-layout",
    "next-component",
    "next-metadata",
    "next-instrumentation",
    "next-instrumentation-client",
    "next-middleware",
    "next-proxy",
    "next-mdx-components",
    "playwright-config",
    "commitlint-config",
    "dependency-cruiser-config",
    "tanstack-route",
    "tanstack-start-entry",
    "sveltekit-route",
    "astro-endpoint",
    "astro-content",
    "vite-config",
    "vitest-config",
    "storybook-config",
    "storybook-preview",
    "storybook-story",
    "angular-file-replacement",
    "angular-server",
    "go-interface",
    "go-test",
    "csharp-extension",
    "csharp-override",
    "swift-codable",
    "swift-override",
    "swift-protocol",
    "csharp-interface",
    "unresolved-base",
    "same-file",
  ]) {
    assert.match(source, new RegExp(`\\| "${reason}"`));
  }
  assert.match(source, /reason\?: DeadExportReason;/);
  assert.match(source, /additionalReasons\?: DeadExportReason\[\];/);
});
