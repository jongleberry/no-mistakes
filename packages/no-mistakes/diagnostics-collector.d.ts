import type * as Api from "./index";
import type { DiagnosticOperations, DiagnosticsResult } from "./diagnostics-types";

export function collectDiagnostics(
  operation: "dependencies",
  options: Api.WithInvocationOptions<Api.TraversePathsOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ImportClosureResult>>>;
export function collectDiagnostics(
  operation: "dependencies",
  options: Api.WithInvocationOptions<Api.TraverseGraphOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.DependencyResult>>>;
export function collectDiagnostics(
  operation: "symbols",
  options: Api.WithInvocationOptions<Api.SymbolsSignatureImpactOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.SignatureImpactResult>>>;
export function collectDiagnostics(
  operation: "symbols",
  options: Api.WithInvocationOptions<Api.SymbolsListOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.SymbolsResult>>>;
export function collectDiagnostics(
  operation: "symbols",
  options: Api.WithInvocationOptions<Api.SymbolsOptions>,
): Promise<
  DiagnosticsResult<Api.WithInvocationResult<Api.SymbolsResult | Api.SignatureImpactResult>>
>;
export function collectDiagnostics(
  operation: "resolveCheck",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.ResolveCheckOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactResolveCheckResult>>>;
export function collectDiagnostics(
  operation: "resolveCheck",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.ResolveCheckFilesOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactResolveCheckBatchResult>>>;
export function collectDiagnostics(
  operation: "flow",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.FlowOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactFlowReport>>>;
export function collectDiagnostics(
  operation: "testsPlan",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.TestsPlanOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactTestPlan>>>;
export function collectDiagnostics(
  operation: "testsTargets",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.TestsTargetsOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactTestsTargetsReport>>>;
export function collectDiagnostics(
  operation: "stringLiterals",
  options: Api.WithInvocationOptions<Api.CompactJsonOptions<Api.StringLiteralsOptions>>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.CompactStringLiteralsResult>>>;
export function collectDiagnostics(
  operation: "resolveCheck",
  options: Api.WithInvocationOptions<Api.ResolveCheckOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ResolveCheckResult>>>;
export function collectDiagnostics(
  operation: "resolveCheck",
  options: Api.WithInvocationOptions<Api.ResolveCheckFilesOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ResolveCheckBatchResult>>>;
export function collectDiagnostics(
  operation: "generatePostgresCatalog",
  options: Api.WithInvocationOptions<Api.PostgresCatalogOptions & { coverage: "ordering" }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.PostgresOrderingCatalog>>>;
export function collectDiagnostics(
  operation: "generatePostgresCatalog",
  options: Api.WithInvocationOptions<Api.PostgresCatalogOptions & { coverage?: "complete" }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.PostgresCompleteCatalog>>>;
export function collectDiagnostics(
  operation: "generatePostgresCatalog",
  options: Api.WithInvocationOptions<Api.PostgresCatalogOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.PostgresCatalog>>>;
export function collectDiagnostics(
  operation: "generatePostgresCatalog",
  options: Api.WithInvocationOptions<Api.PostgresCatalogMarkdownOptions>,
): Promise<DiagnosticsResult<string>>;
export function collectDiagnostics(
  operation: "generatePostgresCatalog",
  options: Api.WithInvocationOptions<
    Api.PostgresCatalogOptions | Api.PostgresCatalogMarkdownOptions
  >,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.PostgresCatalog> | string>>;
export function collectDiagnostics(
  operation: "postgresRequireMatches",
  options: Api.PostgresRequireMatchesOptions,
): Promise<DiagnosticsResult<Api.PostgresMatchReport[]>>;
export function collectDiagnostics(
  operation: "postgresIdempotentInsert",
  options: Api.PostgresIdempotentInsertBatchOptions,
): Promise<DiagnosticsResult<Api.PostgresIdempotentInsertReport>>;
export function collectDiagnostics(
  operation: "postgresLockInventory",
  options: Api.WithInvocationOptions<Api.PostgresLockInventoryOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.LockInventoryReport>>>;
export function collectDiagnostics(
  operation: "resolveConfig",
  options: Api.WithInvocationOptions<Api.ConfigResolveOptions & { view: "declared" }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.DeclaredConfig>>>;
export function collectDiagnostics(
  operation: "resolveConfig",
  options?: Api.WithInvocationOptions<Api.ConfigResolveOptions & { view?: "resolved" }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ResolvedConfig>>>;
export function collectDiagnostics(
  operation: "resolveConfig",
  options: Api.WithInvocationOptions<Api.ConfigResolveOptions>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ResolvedConfig | Api.DeclaredConfig>>>;
export function collectDiagnostics(
  operation: "postgresTableInventory",
  sources: Api.PostgresSqlSource[],
): Promise<DiagnosticsResult<Api.PostgresTableInventory[]>>;
export function collectDiagnostics(
  operation: "parsePostgresSql",
  source: Api.PostgresSqlSource,
): Promise<DiagnosticsResult<Api.PostgresSqlFacts>>;
export function collectDiagnostics(
  operation: "parsePostgresSql",
  sources: Api.PostgresSqlSource[],
): Promise<DiagnosticsResult<Api.PostgresSqlFacts[]>>;
export function collectDiagnostics(
  operation: "extractExecutedPostgresSql",
  options: Api.PostgresSqlOutputRequest,
): Promise<DiagnosticsResult<Api.PostgresSqlOutputReport>>;
export function collectDiagnostics(
  operation: "extractExecutedPostgresSql",
  options: Api.ExecutedPostgresSqlOptions<true> & { includeDiagnostics: true },
): Promise<DiagnosticsResult<Api.ExecutedPostgresSqlReport>>;
export function collectDiagnostics(
  operation: "extractExecutedPostgresSql",
  options: Api.ExecutedPostgresSqlOptions,
): Promise<DiagnosticsResult<Api.ExecutedPostgresSql[]>>;
export function collectDiagnostics(
  operation: "extractExecutedPostgresSql",
  options: Api.ExecutedPostgresSqlOptions<boolean>,
): Promise<DiagnosticsResult<Api.ExecutedPostgresSql[] | Api.ExecutedPostgresSqlReport>>;

export function collectDiagnostics(
  operation: "queueCheck",
  options: Api.WithInvocationOptions<Api.QueueCheckOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.QueueCheckReport>>>;
export function collectDiagnostics(
  operation: "queueCheck",
  options?: Api.WithInvocationOptions<Api.QueueCheckOptions>,
): Promise<DiagnosticsResult<Api.QueueCheckResult>>;

export function collectDiagnostics(
  operation: "reactAnalyze",
  options: Api.WithInvocationOptions<Api.ReactAnalyzeOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ReactAnalyzeReport>>>;
export function collectDiagnostics(
  operation: "reactAnalyze",
  options?: Api.WithInvocationOptions<Api.ReactAnalyzeOptions & { includeDiagnostics?: false }>,
): Promise<DiagnosticsResult<Api.ReactComponentFacts[]>>;
export function collectDiagnostics(
  operation: "reactAnalyze",
  options?: Api.WithInvocationOptions<Api.ReactAnalyzeOptions>,
): Promise<
  DiagnosticsResult<Api.ReactComponentFacts[] | Api.WithInvocationResult<Api.ReactAnalyzeReport>>
>;
export function collectDiagnostics(
  operation: "reactCheck",
  options: Api.WithInvocationOptions<Api.ReactCheckOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ReactCheckReport>>>;
export function collectDiagnostics(
  operation: "reactCheck",
  options?: Api.WithInvocationOptions<Api.ReactCheckOptions & { includeDiagnostics?: false }>,
): Promise<DiagnosticsResult<Api.ReactViolation[]>>;
export function collectDiagnostics(
  operation: "reactCheck",
  options?: Api.WithInvocationOptions<Api.ReactCheckOptions>,
): Promise<
  DiagnosticsResult<Api.ReactViolation[] | Api.WithInvocationResult<Api.ReactCheckReport>>
>;

export function collectDiagnostics(
  operation: "serverRouteList",
  options: Api.WithInvocationOptions<Api.ServerRouteListOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ServerRouteListReport>>>;
export function collectDiagnostics(
  operation: "serverRouteList",
  options?: Api.WithInvocationOptions<Api.ServerRouteListOptions & { includeDiagnostics?: false }>,
): Promise<DiagnosticsResult<Api.ServerRoute[]>>;
export function collectDiagnostics(
  operation: "serverRouteEdges",
  options: Api.WithInvocationOptions<Api.ServerRouteEdgesOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ServerRouteEdgesReport>>>;
export function collectDiagnostics(
  operation: "serverRouteEdges",
  options?: Api.WithInvocationOptions<Api.ServerRouteEdgesOptions & { includeDiagnostics?: false }>,
): Promise<DiagnosticsResult<Api.GraphEdge[]>>;
export function collectDiagnostics(
  operation: "serverRouteRelated",
  options: Api.WithInvocationOptions<Api.ServerRouteRelatedOptions & { includeDiagnostics: true }>,
): Promise<DiagnosticsResult<Api.WithInvocationResult<Api.ServerRouteEdgesReport>>>;
export function collectDiagnostics(
  operation: "serverRouteRelated",
  options: Api.WithInvocationOptions<
    Api.ServerRouteRelatedOptions & { includeDiagnostics?: false }
  >,
): Promise<DiagnosticsResult<Api.GraphEdge[]>>;
/** Arguments must satisfy every operation in a selector union. */
export type DiagnosticArguments<K extends keyof DiagnosticOperations> = (
  K extends unknown ? (...args: Parameters<DiagnosticOperations[K]>) => void : never
) extends (...args: infer Args) => void
  ? Args
  : never;

/** Collect verbose diagnostics without stderr output or changing the operation result. */
export function collectDiagnostics<K extends keyof DiagnosticOperations>(
  operation: K,
  ...args: DiagnosticArguments<K>
): Promise<DiagnosticsResult<Awaited<ReturnType<DiagnosticOperations[K]>>>>;
