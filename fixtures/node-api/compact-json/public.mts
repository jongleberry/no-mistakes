import * as api from "../../../packages/no-mistakes/index.js";

declare const resolveCheck: api.ResolveCheckOptions;
const resolveCheckFull: api.ResolveCheckResult = await api.resolveCheck(resolveCheck);
const resolveCheckReport: api.ResolveCheckResult = (
  await api.collectDiagnostics("resolveCheck", resolveCheck)
).result;
const resolveCheckOptions = { ...resolveCheck, format: "compact-json" as const };
const resolveCheckCompact: api.CompactResolveCheckResult =
  await api.resolveCheck(resolveCheckOptions);
const resolveCheckCollected = (await api.collectDiagnostics("resolveCheck", resolveCheckOptions))
  .result;
const resolveCheckVersion: 1 = resolveCheckCollected.compactVersion;
const resolveCheckWarnings: api.ResolveCheckWarning[] | undefined = resolveCheckFull.warnings;
const resolveCheckCompactWarnings: api.CompactResolveCheckWarning[] | undefined =
  resolveCheckCompact.warnings;
const resolveCheckMessages: Record<string, string> | undefined = resolveCheckCompact.messages;
void resolveCheckWarnings;
void resolveCheckCompactWarnings;
void resolveCheckMessages;

declare const resolveCheckFiles: api.ResolveCheckFilesOptions;
const resolveCheckFilesFull: api.ResolveCheckBatchResult =
  await api.resolveCheck(resolveCheckFiles);
const resolveCheckFilesReport: api.ResolveCheckBatchResult = (
  await api.collectDiagnostics("resolveCheck", resolveCheckFiles)
).result;
const resolveCheckFilesOptions = { ...resolveCheckFiles, format: "compact-json" as const };
const resolveCheckFilesCompact: api.CompactResolveCheckBatchResult =
  await api.resolveCheck(resolveCheckFilesOptions);
const resolveCheckFilesCollected = (
  await api.collectDiagnostics("resolveCheck", resolveCheckFilesOptions)
).result;
const resolveCheckFilesVersion: 1 = resolveCheckFilesCollected.compactVersion;

declare const batchedFlow: api.BatchedFlowOptions;
const batchedFlowFull: api.FlowReport = await api.flow(batchedFlow);

declare const flow: api.FlowOptions;
const flowFull: api.FlowReport = await api.flow(flow);
const flowReport: api.FlowReport = (await api.collectDiagnostics("flow", flow)).result;
const flowOptions = { ...flow, format: "compact-json" as const };
const flowCompact: api.CompactFlowReport = await api.flow(flowOptions);
const flowCollected = (await api.collectDiagnostics("flow", flowOptions)).result;
const flowVersion: 1 = flowCollected.compactVersion;

declare const testsPlan: api.TestsPlanOptions;
const testsPlanFull: api.TestPlan = await api.testsPlan(testsPlan);
const testsPlanReport: api.TestPlan = (await api.collectDiagnostics("testsPlan", testsPlan)).result;
const testsPlanOptions = { ...testsPlan, format: "compact-json" as const };
const testsPlanCompact: api.CompactTestPlan = await api.testsPlan(testsPlanOptions);
const testsPlanCollected = (await api.collectDiagnostics("testsPlan", testsPlanOptions)).result;
const testsPlanVersion: 1 = testsPlanCollected.compactVersion;

declare const testsTargets: api.TestsTargetsOptions;
const testsTargetsFull: api.TestsTargetsReport = await api.testsTargets(testsTargets);
const testsTargetsReport: api.TestsTargetsReport = (
  await api.collectDiagnostics("testsTargets", testsTargets)
).result;
const testsTargetsOptions = { ...testsTargets, format: "compact-json" as const };
const testsTargetsCompact: api.CompactTestsTargetsReport =
  await api.testsTargets(testsTargetsOptions);
const testsTargetsCollected = (await api.collectDiagnostics("testsTargets", testsTargetsOptions))
  .result;
const testsTargetsVersion: 1 = testsTargetsCollected.compactVersion;

declare const stringLiterals: api.StringLiteralsOptions;
const stringLiteralsFull: api.StringLiteralsResult = await api.stringLiterals(stringLiterals);
const stringLiteralsReport: api.StringLiteralsResult = (
  await api.collectDiagnostics("stringLiterals", stringLiterals)
).result;
const stringLiteralsOptions = { ...stringLiterals, format: "compact-json" as const };
const stringLiteralsCompact: api.CompactStringLiteralsResult =
  await api.stringLiterals(stringLiteralsOptions);
const stringLiteralsCollected = (
  await api.collectDiagnostics("stringLiterals", stringLiteralsOptions)
).result;
const stringLiteralsVersion: 1 = stringLiteralsCollected.compactVersion;

// @ts-expect-error Empty unresolved arrays are omitted.
resolveCheckCollected.unresolved.length;
// @ts-expect-error Only the batch envelope carries the version.
resolveCheckFilesCollected.results[0].compactVersion;
// @ts-expect-error Empty unresolved file arrays are omitted.
resolveCheckFilesCollected.unresolvedFiles.length;
api.testsComment({ planJson: testsPlanCompact });
api.testsGraph({ planJson: testsPlanCompact });
api.testsWhy({ test: "dynamic.test.mjs", planJson: testsPlanCompact });
const batchFlow: api.BatchedJsonOptions<api.FlowOptions> = flowOptions;
api.analyzeProject({
  reports: [
    { type: "resolveCheck", file: "a.ts", format: "compact-json" },
    { type: "testsPlan", framework: "vitest", changedFiles: ["a.ts"], format: "compact-json" },
    { type: "testsTargets", framework: "vitest", files: ["a.ts"], format: "compact-json" },
    { type: "flow", ...batchFlow },
    { type: "stringLiterals", files: ["a.ts"], format: "compact-json" },
  ],
});
