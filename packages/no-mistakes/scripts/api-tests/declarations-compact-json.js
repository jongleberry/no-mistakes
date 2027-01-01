const {
  assertFixturesCompile,
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
} = require("./context");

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
    "export interface CompactResolveCheckRow",
    "export interface CompactResolveCheckWarning",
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

// no-mistakes-timeout-reason: typechecks public overloads with the TypeScript compiler
test("typed options and compact results work directly and through diagnostics", () => {
  assertFixturesCompile(
    [join(packageRoot, "../../fixtures/node-api/compact-json/public.mts")],
    (ts) => ({
      noEmit: true,
      strict: true,
      skipLibCheck: false,
      types: [],
      target: ts.ScriptTarget.ESNext,
      module: ts.ModuleKind.NodeNext,
      moduleResolution: ts.ModuleResolutionKind.NodeNext,
    }),
  );
}, 20_000);
