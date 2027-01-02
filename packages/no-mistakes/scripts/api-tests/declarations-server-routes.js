const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("ServerRouteFramework includes bun, nextjs, and tanstack-start", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export type ServerRouteFramework =[\s\S]*?"bun"/);
  assert.match(reportTypes, /export type ServerRouteFramework =[\s\S]*?"nextjs"/);
  assert.match(reportTypes, /export type ServerRouteFramework =[\s\S]*?"tanstack-start"/);
});

test("ServerRouteFramework includes filesystem endpoints", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export type ServerRouteFramework =[^;]*"astro"[^;]*"sveltekit"/);
});

test("GraphEdge and DependencyFile declare optional uncertain boolean", () => {
  const reportTypes = readFileSync(join(packageRoot, "report-types.d.ts"), "utf8");
  assert.match(reportTypes, /export interface GraphEdge \{[^}]*uncertain\?: boolean;/);
  const traversalTypes = readFileSync(join(packageRoot, "traversal-types.d.ts"), "utf8");
  assert.match(traversalTypes, /export interface DependencyFile \{[^}]*uncertain\?: boolean;/);
});
