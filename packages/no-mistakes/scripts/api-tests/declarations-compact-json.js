const { assert, test, readFileSync, join, packageRoot } = require("./context");

test("compact JSON v1 types are exported", () => {
  const types = readFileSync(join(packageRoot, "types.d.ts"), "utf8");
  assert.match(types, /export type \* from "\.\/compact-json-types";/);

  const compact = readFileSync(join(packageRoot, "compact-json-types.d.ts"), "utf8");
  for (const name of [
    'export type JsonOutputFormat = "json" | "compact-json";',
    "export type CompactJsonVersion = 1;",
    "export interface CompactStringLiteralItem",
    "export interface CompactStringLiteralGroup",
    "export interface CompactStringLiteralsResult",
    "export interface CompactFlowEdge",
    "export interface CompactFlowReport",
    "export interface CompactResolveCheckImport",
    "export interface CompactResolveCheckResult",
    "export interface CompactResolveCheckBatchResult",
    "export interface CompactTestPlanWarning",
    "export interface CompactTestPlan",
    "export interface CompactTargetWarning",
    "export interface CompactTestTargetRow",
    "export interface CompactTestsTargetsReport",
  ]) {
    assert.ok(compact.includes(name), `missing ${name}`);
  }
});

test("compact JSON overloads return their corresponding compact reports", () => {
  const indexDts = readFileSync(join(packageRoot, "index.d.ts"), "utf8");
  const overloads = indexDts.matchAll(
    /export function (\w+)\(\s+options: WithInvocationOptions<(\w+) & \{ format: "compact-json" \}>,?\s*\): Promise<WithInvocationResult<(\w+)>>;/g,
  );
  assert.deepEqual(
    Array.from(overloads, ([, method, options, result]) => [method, options, result]),
    [
      ["resolveCheck", "ResolveCheckOptions", "CompactResolveCheckResult"],
      ["resolveCheck", "ResolveCheckFilesOptions", "CompactResolveCheckBatchResult"],
      ["flow", "FlowOptions", "CompactFlowReport"],
      ["testsPlan", "TestsPlanOptions", "CompactTestPlan"],
      ["testsTargets", "TestsTargetsOptions", "CompactTestsTargetsReport"],
    ],
  );

  const stringLiteralsDts = readFileSync(join(packageRoot, "string-literal-types.d.ts"), "utf8");
  assert.match(stringLiteralsDts, /CompactStringLiteralsResult/);
  assert.match(stringLiteralsDts, /format\?: JsonOutputFormat;/);
});
