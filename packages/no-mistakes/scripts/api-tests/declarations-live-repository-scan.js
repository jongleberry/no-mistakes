const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("live repository scan options expose roots, fixtures, enumerators, and unresolved policy", () => {
  const types = readFileSync(join(packageRoot, "test-no-live-repository-scan-types.d.ts"), "utf8");
  const expectations = [
    /export type TestNoLiveRepositoryScanLanguage = "typescript" \| "rust" \| "go" \| "csharp" \| "swift";/,
    /export interface TestNoLiveRepositoryScanOptions/,
    /language\?: TestNoLiveRepositoryScanLanguage;/,
    /entrypoints\?: string\[\];/,
    /baselineFile\?: string;/,
    /export type TestNoLiveRepositoryScanRoot/,
    /export interface TestNoLiveRepositoryScanEnumerator/,
    /roots\?: TestNoLiveRepositoryScanRoot\[\];/,
    /excludeRoots\?: string \| string\[\];/,
    /fixtureDirs\?: string\[\];/,
    /enumerators\?: TestNoLiveRepositoryScanEnumerator\[\];/,
    /unresolvedRoot\?: "advise" \| "report";/,
    /export interface TestNoLiveRepositoryScanRuntimeAsset/,
    /runtimeAssets\?: TestNoLiveRepositoryScanRuntimeAsset\[\];/,
    /export interface TestNoLiveRepositoryScanAnalyzer/,
    /command: string;/,
    /args\?: string\[\];/,
    /analyzers\?: TestNoLiveRepositoryScanAnalyzer\[\];/,
    /unanalyzable\?: Unanalyzable;/,
    /root: string;/,
    /reason: string;/,
  ];
  for (const expectation of expectations) {
    assert.match(types, expectation);
  }
  assert.match(
    readFileSync(join(packageRoot, "types.d.ts"), "utf8"),
    /export type \* from "\.\/test-no-live-repository-scan-types";/,
  );
});
