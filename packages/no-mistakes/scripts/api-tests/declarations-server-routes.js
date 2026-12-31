const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("ServerRouteFramework includes bun", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export type ServerRouteFramework =[\s\S]*?"bun"/);
});

test("ServerRouteFramework includes filesystem endpoints", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export type ServerRouteFramework =[^;]*"astro"[^;]*"sveltekit"/);
});
