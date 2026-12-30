const {
  assert,
  test,
  readFileSync,
  join,
  packageRoot,
  repositoryRoot,
  assertFixturesCompile,
} = require("./context");

test("saved artifact declarations expose CLI snake_case input forms", () => {
  const planTypes = readFileSync(join(packageRoot, "test-plan-document-types.d.ts"), "utf8");
  const auditTypes = readFileSync(join(packageRoot, "test-audit-types.d.ts"), "utf8");
  assert.match(planTypes, /export type SnakeCaseSavedTestPlan =/);
  assert.match(planTypes, /compactVersion: CompactJsonVersion/);
  assert.match(planTypes, /compact_version: CompactJsonVersion/);
  assert.match(planTypes, /planJson\?: SavedTestPlan \| SnakeCaseSavedTestPlan \| string \}/);
  assert.match(auditTypes, /export type TestAuditEmbeddedPlan =/);
  assert.match(auditTypes, /export type SnakeCaseTestAuditPlanArtifact =/);
  assert.match(auditTypes, /export type SnakeCaseTestAuditObservationsArtifact =/);
  assert.match(auditTypes, /SnakeCaseTestAuditPlanArtifact \| string;/);
  assert.match(auditTypes, /SnakeCaseTestAuditObservationsArtifact \| string;/);
});

// no-mistakes-timeout-reason: typechecks public artifact input types with the TypeScript compiler
test("CLI snake_case saved plans and audit artifacts compile through the public declarations", () => {
  assertFixturesCompile(
    [join(repositoryRoot, "fixtures/node-api/saved-artifact-types/public.mts")],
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
