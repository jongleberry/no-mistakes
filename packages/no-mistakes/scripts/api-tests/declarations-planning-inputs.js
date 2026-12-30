require("./plan-threshold");
const { createRequire } = require("node:module");
const { assert, join, packageRoot, readFileSync, repositoryRoot, test } = require("./context");
const ts = createRequire(require.resolve("@storybook/react"))("typescript");

// no-mistakes-timeout-reason: typechecks the public planning input fixture through the TypeScript program API
test("planning inputs enforce Git revision pairs and expose both patch forms", () => {
  const fixture = join(repositoryRoot, "fixtures/node-api/planning-parity/public.mts");
  const program = ts.createProgram([fixture], {
    noEmit: true,
    strict: true,
    skipLibCheck: true,
    types: [],
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
  });
  assert.deepEqual(
    ts
      .getPreEmitDiagnostics(program)
      .map((diagnostic) => ts.flattenDiagnosticMessageText(diagnostic.messageText, "\n")),
    [],
  );
}, 20_000);

test("test plan declarations require current results but accept saved legacy plan documents", () => {
  const declarations = [
    "test-types.d.ts",
    "test-plan-result-types.d.ts",
    "test-plan-document-types.d.ts",
  ]
    .map((file) => readFileSync(join(packageRoot, file), "utf8"))
    .join("\n");

  for (const pattern of [
    /export interface TestPlan \{\n  \/\*\* Complete deterministic changed-file inventory/,
    /\n  changedFiles: string\[\];/,
    /export interface TestPlan \{[^}]*unaccountedChangedFiles\?: string\[\];/,
    /export interface SelectedTest \{[^}]*fullSuite\?: boolean;[^}]*fullSuiteReason\?: string;/,
    /export type SelectedTestKind = "support";/,
    /export interface SelectedTest \{[^}]*kind\?: SelectedTestKind;/,
    /export type SavedTestPlan =[\s\S]*Omit<TestPlan, "changedFiles"> & \{ changedFiles\?: string\[\] \}/,
    /\| \{ plan\?: never; planJson\?: SavedTestPlan \| SnakeCaseSavedTestPlan \| string \}/,
    /export interface WhyStep \{[^}]*fallbackReason\?: string;/,
    /export type TestsWhyOptions = SavedPlanInput & \{[\s\S]*framework\?: "cargo";/,
    /export interface TestsPlanOptionsBase \{/,
    /environment\?: string;/,
    /export type UnresolvedTestConfig = "warn" \| "error";/,
    /unresolvedConfig\?: UnresolvedTestConfig;/,
    /export type ReportSizeLimit = number \| "off";/,
    /reportSizeLimit\?: ReportSizeLimit;/,
    /export type FullWarningFiles = boolean;/,
    /fullWarningFiles\?: FullWarningFiles;/,
    /export type FullSuiteThreshold =/,
    /fullSuiteThreshold\?: FullSuiteThreshold;/,
    /export type TestsPlanOptions =/,
    /export type TestPlanFramework =\n  \| "vitest"\n  \| "playwright"\n  \| "dotnet"\n  \| "swift"\n  \| "python"\n  \| "go"\n  \| "cargo"\n  \| "rails"\n  \| "php"\n  \| "java"\n  \| "kotlin"\n  \| "elixir"\n  \| "dart"\n  \| "bun"\n  \| "node"\n  \| "jest";/,
    /directTestOwner: true;[\s\S]*framework: TestPlanFramework;/,
    /framework: TestPlanFramework;[\s\S]*entrypoints\?: never;/,
    /limitPercent\?: never;[\s\S]*limitFiles\?: never;/,
    /globalConfigFallback\?: never;\s*unresolvedConfig\?: never;[\s\S]*directTestOwner\?: false(?:;|\s*\})/,
    /export interface TestPlanGroup \{[^}]*truncated\?: true;[^}]*selectedCount\?: number;[^}]*candidateCount\?: number;/,
    /export interface TestPlanIncompleteness \{/,
    /export type TestPlanIncompletenessKind = "dependency-baseline-missing";/,
    /incomplete\?: TestPlanIncompleteness\[\];/,
    /export type TestPlanInventoryScope = "repository" \| "projects";/,
    /export interface TestPlanInventorySources \{/,
    /export interface TestPlanInventoryProject \{/,
    /export interface TestPlanInventory \{/,
    /inventory\?: TestPlanInventory;/,
  ]) {
    assert.match(declarations, pattern);
  }
  assert.doesNotMatch(declarations, /TestPlan\["incomplete"\]/);
  assert.doesNotMatch(declarations, /TestPlan\["inventory"\]/);
});
