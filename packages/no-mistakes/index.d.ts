import type { TypeScriptModulesOptions, TypeScriptModulesReport } from "./typescript-module-types";
export type * from "./typescript-module-types";
/** Analyze selected TS/JS modules asynchronously with source-local binding semantics. */
import type { PostgresSqlSource, PostgresSqlFacts } from "./postgres-source-types";
export { postgresRequireMatches } from "./postgres-required-predicates-types";
export { extractExecutedPostgresSql } from "./executed-postgres-sql-types";
export * from "./postgres-source-types";
/** Parse SQL on the native async worker without repository I/O or a database. */
export function parsePostgresSql(source: PostgresSqlSource): Promise<PostgresSqlFacts>;
export function parsePostgresSql(sources: PostgresSqlSource[]): Promise<PostgresSqlFacts[]>;

import type {
  CheckReport,
  CompactFlowReport,
  CompactJsonOptions,
  CompactResolveCheckBatchResult,
  CompactResolveCheckResult,
  CompactTestPlan,
  CompactTestsTargetsReport,
  AnalyzeProjectOptions,
  AnalyzeProjectResult,
  CallSitesOptions,
  CallSitesResult,
  CheckOptions,
  DeadExportsOptions,
  DeadExportsResult,
  DependencyResult,
  ExportsOfOptions,
  ExportsOfResult,
  FetchReport,
  FetchesOptions,
  FlowOptions,
  FlowReport,
  ImportUsagesOptions,
  ImportUsagesResult,
  ImportersOptions,
  ImportersResult,
  MermaidValidationOptions,
  MermaidValidationResult,
  ResolveCheckOptions,
  ResolveCheckFilesOptions,
  ResolveCheckResult,
  ResolveCheckBatchResult,
  PlaywrightCheckOptions,
  PlaywrightOptions,
  PlaywrightTestsOptions,
  PlaywrightCoverageReport,
  PlaywrightEdgesReport,
  PlaywrightRelatedReport,
  PlaywrightTestsReport,
  PlaywrightRelatedOptions,
  SignatureImpactResult,
  SymbolsListOptions,
  SymbolsOptions,
  SymbolsResult,
  SymbolsSignatureImpactOptions,
  TestGraph,
  TestPlan,
  TestsImpactOptions,
  TestsPlanDocumentOptions,
  TestsPlanOptions,
  TestsTargetsOptions,
  TestsTargetsReport,
  TestsWhyOptions,
  TraverseGraphOptions,
  TraverseOptions,
  TraversePathsOptions,
  ImportClosureResult,
  WhyStep,
  WithInvocationOptions,
  WithInvocationResult,
  WriteCheckBaselineOptions,
  WritePlanningImpactArtifactsOptions,
  PlanningImpactArtifacts,
} from "./types";
export type { QueueRateLimitFindingKind, QueueWaitFindingKind } from "./queue-report-types";
export type * from "./queue-factory-types";
export * from "./types";
export type { FullWarningFiles, PythonTestConfig, PythonTestRunner } from "./test-types";
export * from "./index-ci-infra";
export * from "./index-complexity";
export * from "./index-dynamodb";
export * from "./index-postgres-lock-inventory";
export * from "./index-queues";
export * from "./index-server";
export * from "./index-react";

export function dependencies(
  options: WithInvocationOptions<TraversePathsOptions>,
): Promise<WithInvocationResult<ImportClosureResult>>;
export function dependencies(
  options: WithInvocationOptions<TraverseGraphOptions>,
): Promise<WithInvocationResult<DependencyResult>>;
export function dependents(
  options: WithInvocationOptions<TraverseOptions>,
): Promise<WithInvocationResult<DependencyResult>>;
/** @deprecated Use dependents() instead. */
export function related(
  options: WithInvocationOptions<TraverseOptions>,
): Promise<WithInvocationResult<DependencyResult>>;
export function analyzeProject(
  options: WithInvocationOptions<AnalyzeProjectOptions>,
): Promise<WithInvocationResult<AnalyzeProjectResult>>;
export function writePlanningImpactArtifacts(
  options: WithInvocationOptions<WritePlanningImpactArtifactsOptions>,
): Promise<WithInvocationResult<PlanningImpactArtifacts>>;
export function symbols(
  options: WithInvocationOptions<SymbolsSignatureImpactOptions>,
): Promise<WithInvocationResult<SignatureImpactResult>>;
export function symbols(
  options: WithInvocationOptions<SymbolsListOptions>,
): Promise<WithInvocationResult<SymbolsResult>>;
export function symbols(
  options: WithInvocationOptions<SymbolsOptions>,
): Promise<WithInvocationResult<SymbolsResult | SignatureImpactResult>>;
export function importUsages(
  options?: WithInvocationOptions<ImportUsagesOptions>,
): Promise<WithInvocationResult<ImportUsagesResult>>;
export function importers(
  options: WithInvocationOptions<ImportersOptions>,
): Promise<WithInvocationResult<ImportersResult>>;
export function exportsOf(
  options: WithInvocationOptions<ExportsOfOptions>,
): Promise<WithInvocationResult<ExportsOfResult>>;
export function deadExports(
  options: WithInvocationOptions<DeadExportsOptions>,
): Promise<WithInvocationResult<DeadExportsResult>>;
export function callSites(
  options: WithInvocationOptions<CallSitesOptions>,
): Promise<WithInvocationResult<CallSitesResult>>;
export function resolveCheck(
  options: WithInvocationOptions<CompactJsonOptions<ResolveCheckOptions>>,
): Promise<WithInvocationResult<CompactResolveCheckResult>>;
export function resolveCheck(
  options: WithInvocationOptions<CompactJsonOptions<ResolveCheckFilesOptions>>,
): Promise<WithInvocationResult<CompactResolveCheckBatchResult>>;
export function resolveCheck(
  options: WithInvocationOptions<ResolveCheckOptions & { format?: "json" }>,
): Promise<WithInvocationResult<ResolveCheckResult>>;
export function resolveCheck(
  options: WithInvocationOptions<ResolveCheckFilesOptions & { format?: "json" }>,
): Promise<WithInvocationResult<ResolveCheckBatchResult>>;
export function fetches(
  options?: WithInvocationOptions<FetchesOptions>,
): Promise<WithInvocationResult<FetchReport>>;
export function flow(
  options: WithInvocationOptions<CompactJsonOptions<FlowOptions>>,
): Promise<WithInvocationResult<CompactFlowReport>>;
export function flow(
  options: WithInvocationOptions<FlowOptions & { format?: "json" }>,
): Promise<WithInvocationResult<FlowReport>>;
/**
 * Run configured checks, including migration-backed PostgreSQL key type checks.
 * A full check rejects missing in-scope literal includes for test-no-duplicate-bodies.
 * An unresolved partition primary index preserves local foreign-key findings throughout the subtree.
 * Key-type checks retain inherited leaf findings for columns no visible ancestor can check.
 * Migration-backed query checks recognize inherited foreign keys on direct leaf writes.
 */
export function check(
  options?: WithInvocationOptions<CheckOptions>,
): Promise<WithInvocationResult<CheckReport>>;

/** Create, prune, or (with `allowGrowth`) accept growth in the baseline configured by `baselineRatchet`. Writes JSON Lines v2 for .jsonl paths and JSON v1 otherwise. */
export function writeCheckBaseline(
  options?: WithInvocationOptions<WriteCheckBaselineOptions>,
): Promise<WithInvocationResult<CheckReport>>;

export function validateMermaidMarkdown(
  options: WithInvocationOptions<MermaidValidationOptions>,
): Promise<WithInvocationResult<MermaidValidationResult>>;
/** Follows reachable component scripts, MDX ESM imports, and relative Angular template and style assets. */
export function testsPlan(
  options: WithInvocationOptions<CompactJsonOptions<TestsPlanOptions>>,
): Promise<WithInvocationResult<CompactTestPlan>>;
export function testsPlan(
  options: WithInvocationOptions<TestsPlanOptions & { format?: "json" }>,
): Promise<WithInvocationResult<TestPlan>>;
export function testsImpact(
  options: WithInvocationOptions<TestsImpactOptions>,
): Promise<WithInvocationResult<TestPlan>>;
export function testsTargets(
  options: WithInvocationOptions<CompactJsonOptions<TestsTargetsOptions>>,
): Promise<WithInvocationResult<CompactTestsTargetsReport>>;
export function testsTargets(
  options: WithInvocationOptions<TestsTargetsOptions & { format?: "json" }>,
): Promise<WithInvocationResult<TestsTargetsReport>>;
export function testsWhy(
  options: WithInvocationOptions<TestsWhyOptions>,
): Promise<WithInvocationResult<Record<string, WhyStep[]>>>;
export function testsComment(
  options: WithInvocationOptions<TestsPlanDocumentOptions>,
): Promise<string>;
export function testsGraph(
  options: WithInvocationOptions<TestsPlanDocumentOptions>,
): Promise<WithInvocationResult<TestGraph>>;
export function testsGraphMermaid(
  options: WithInvocationOptions<TestsPlanDocumentOptions>,
): Promise<string>;
export function playwrightCheck(
  options?: WithInvocationOptions<PlaywrightCheckOptions>,
): Promise<PlaywrightCoverageReport>;
export function playwrightEdges(
  options?: WithInvocationOptions<PlaywrightOptions>,
): Promise<PlaywrightEdgesReport>;
export function playwrightRelated(
  options: WithInvocationOptions<PlaywrightRelatedOptions>,
): Promise<PlaywrightRelatedReport>;
export function playwrightTests(
  options?: WithInvocationOptions<PlaywrightTestsOptions>,
): Promise<PlaywrightTestsReport>;

export function runCli(args: string[]): Promise<number>;

export { changesDiff } from "./changes-types";
