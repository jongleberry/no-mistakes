const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("Playwright reports mark values that an element may never get", () => {
  const rows = readFileSync(join(packageRoot, "playwright-report-types.d.ts"), "utf8");
  const reports = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(rows, /interface PlaywrightCoverageSelector [^}]*uncertain\?: boolean;/);
  assert.match(reports, /possibleDuplicateSelectors\?: PlaywrightDuplicateSelector\[\];/);
});
