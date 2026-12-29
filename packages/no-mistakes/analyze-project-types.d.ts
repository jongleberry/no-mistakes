import type { TestsAuditOptions } from "./test-audit-types";
import type { CiTopologyOptions } from "./workflow-topology-types";
import type { CiEnvOptions, CiImpactOptions, ImpactedChecksOptions } from "./ci-types";
import type { FetchesOptions, FlowOptions } from "./flow-types";
import type { ImportUsagesOptions } from "./import-usage-types";
import type { SqlRelationsOptions } from "./sql-relation-types";
import type { StaticCallPropertiesOptions } from "./static-call-property-types";
import type { StringLiteralsOptions } from "./string-literal-types";
import type { MermaidValidationOptions } from "./mermaid-types";
import type {
  DataPwOptions,
  EffectsOptions,
  RegistryExtensionOptions,
  RscCallersOptions,
} from "./named-query-types";
import type {
  CallSitesOptions,
  DeadExportsOptions,
  ExportsOfOptions,
  ImportersOptions,
  ResolveCheckFilesOptions,
  ResolveCheckOptions,
} from "./query-types";
import type {
  ProjectOptions,
  ProjectScopeOptions,
  QueueCheckOptions,
  QueueEdgesOptions,
  QueueRelatedOptions,
  ReactAnalyzeOptions,
  ReactCheckOptions,
  ReactUsagesOptions,
  ServerContractsOptions,
  ServerRouteDiagnosticsOptions,
  ServerRouteEdgesOptions,
  ServerRouteListOptions,
  ServerRouteRelatedOptions,
} from "./project-option-types";
import type {
  InfraOutputsOptions,
  InfraResourceRefsOptions,
  InfraTestForOptions,
  PlaywrightCheckOptions,
  PlaywrightOptions,
  PlaywrightRelatedOptions,
  PlaywrightTestsOptions,
  SwiftOptions,
} from "./report-types";
import type {
  LockfileDiffOptions,
  TestsImpactOptions,
  TestsPlanDocumentOptions,
  TestsPlanOptions,
  TestsTargetsOptions,
  TestsWhyOptions,
} from "./test-types";
import type {
  CheckOptions,
  SymbolsListOptions,
  SymbolsSignatureImpactOptions,
  TraverseGraphOptions,
  TraverseOptions,
  TraversePathsOptions,
} from "./traversal-types";

/** Shared `analyzeProject()` options after the request-level `root`/`tsconfig`/`config`. */
export type BatchedProjectOptions = Omit<ProjectOptions, "root" | "tsconfig" | "config">;
export type BatchedJsonOptions<T> = T extends unknown
  ? Omit<T, "format"> & { format?: import("./compact-json-types").JsonOutputFormat }
  : never;
export type BatchedFlowOptions = Omit<
  BatchedJsonOptions<FlowOptions>,
  "root" | "tsconfig" | "config"
>;
export type BatchedTraverseOptions = TraverseOptions & Pick<ProjectScopeOptions, "config">;
export type BatchedDependencyTraverseOptions = (TraverseGraphOptions | TraversePathsOptions) &
  Pick<ProjectScopeOptions, "config">;
export type BatchedQueueCheckOptions = Omit<QueueCheckOptions, "root" | "tsconfig" | "config">;
export type BatchedQueueRelatedOptions = BatchedRootTsConfigOptions<QueueRelatedOptions>;
export type BatchedServerRouteRelatedOptions =
  BatchedRootTsConfigOptions<ServerRouteRelatedOptions> & ServerRouteDiagnosticsOptions;
export type BatchedReactUsagesOptions = ReactUsagesOptions;
export type BatchedCheckOptions = Pick<
  CheckOptions,
  "root" | "tsconfig" | "config" | "includeSuppressed" | "effort"
> &
  Pick<
    CheckOptions,
    | "includeRunnerConfigDeadlines"
    | "includeSqlVerdicts"
    | "base"
    | "only"
    | "skip"
    | "connectionEnv"
    | "catalogConflicts"
    | "catalogConflictTreatment"
  >;
export type BatchedQueryFileOptions<T> = Omit<T, "root" | "tsconfig">;
export type BatchedRootConfigOptions<T> = Omit<T, "root" | "config">;
export type BatchedRootTsConfigOptions<T> = T extends unknown
  ? Omit<T, "root" | "tsconfig" | "config">
  : never;

export type AnalyzeProjectReportRequest =
  | ({ type: "dependencies"; id?: string } & BatchedDependencyTraverseOptions)
  | ({ type: "dependents"; id?: string } & BatchedTraverseOptions)
  | ({
      /** @deprecated Use "dependents" instead. */
      type: "related";
      id?: string;
    } & BatchedTraverseOptions)
  | ({ type: "symbols"; id?: string } & (SymbolsListOptions | SymbolsSignatureImpactOptions))
  | ({ type: "importUsages"; id?: string } & Omit<ImportUsagesOptions, "root">)
  | ({ type: "sqlRelations"; id?: string } & Omit<SqlRelationsOptions, "root">)
  | ({ type: "stringLiterals"; id?: string } & Omit<
      BatchedJsonOptions<StringLiteralsOptions>,
      "root"
    >)
  | ({ type: "staticCallProperties"; id?: string } & Omit<StaticCallPropertiesOptions, "root">)
  | ({ type: "flow"; id?: string } & BatchedFlowOptions)
  | ({ type: "effects"; id?: string } & Omit<EffectsOptions, "root" | "tsconfig" | "config">)
  | ({ type: "rscCallers"; id?: string } & Omit<RscCallersOptions, "root" | "tsconfig" | "config">)
  | ({ type: "queues"; id?: string } & BatchedProjectOptions)
  | ({ type: "queueEdges"; id?: string } & BatchedRootTsConfigOptions<QueueEdgesOptions>)
  | ({ type: "queueCheck"; id?: string } & BatchedQueueCheckOptions)
  | ({ type: "queueRelated"; id?: string } & BatchedQueueRelatedOptions)
  | ({ type: "serverRoutes"; id?: string } & BatchedProjectOptions)
  | ({ type: "serverContracts"; id?: string } & BatchedRootTsConfigOptions<ServerContractsOptions>)
  | ({ type: "serverRouteList"; id?: string } & BatchedRootTsConfigOptions<ServerRouteListOptions> &
      ServerRouteDiagnosticsOptions)
  | ({
      type: "serverRouteEdges";
      id?: string;
    } & BatchedRootTsConfigOptions<ServerRouteEdgesOptions> &
      ServerRouteDiagnosticsOptions)
  | ({ type: "serverRouteRelated"; id?: string } & BatchedServerRouteRelatedOptions)
  | ({ type: "reactAnalyze"; id?: string } & BatchedRootTsConfigOptions<ReactAnalyzeOptions>)
  | ({ type: "reactCheck"; id?: string } & BatchedRootTsConfigOptions<ReactCheckOptions>)
  | ({ type: "reactUsages"; id?: string } & BatchedReactUsagesOptions)
  | ({ type: "playwrightCheck"; id?: string } & Omit<PlaywrightCheckOptions, "root" | "config">)
  | ({ type: "playwrightEdges"; id?: string } & Omit<PlaywrightOptions, "root" | "config">)
  | ({ type: "playwrightTests"; id?: string } & Omit<PlaywrightTestsOptions, "root" | "config">)
  | ({ type: "playwrightRelated"; id?: string } & Omit<PlaywrightRelatedOptions, "root" | "config">)
  | ({ type: "check"; id?: string } & BatchedCheckOptions)
  | ({ type: "importers"; id?: string } & BatchedQueryFileOptions<ImportersOptions>)
  | ({ type: "exportsOf"; id?: string } & BatchedQueryFileOptions<ExportsOfOptions>)
  | ({ type: "deadExports"; id?: string } & BatchedQueryFileOptions<DeadExportsOptions>)
  | ({ type: "callSites"; id?: string } & BatchedQueryFileOptions<CallSitesOptions>)
  | ({
      type: "resolveCheck";
      id?: string;
    } & BatchedQueryFileOptions<BatchedJsonOptions<ResolveCheckOptions | ResolveCheckFilesOptions>>)
  | {
      /** Checks the union of seed and reachable files from dependency reports in this request. */
      type: "resolveCheckDependencies";
      id?: string;
      dependencyReportIds: string[];
      /** Project root. Defaults to the current working directory. */
      root?: string;
      /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
      tsconfig?: string;
      /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
      config?: string;
    }
  | ({ type: "fetches"; id?: string } & BatchedRootConfigOptions<FetchesOptions>)
  | ({ type: "dataPw"; id?: string } & BatchedRootConfigOptions<DataPwOptions>)
  | ({ type: "registryExtension"; id?: string } & Omit<RegistryExtensionOptions, "root">)
  | ({ type: "testsAudit"; id?: string } & TestsAuditOptions)
  | ({ type: "testsPlan"; id?: string } & BatchedRootTsConfigOptions<
      BatchedJsonOptions<TestsPlanOptions>
    >)
  | ({ type: "testsImpact"; id?: string } & BatchedRootTsConfigOptions<TestsImpactOptions>)
  | ({ type: "testsTargets"; id?: string } & Omit<
      BatchedJsonOptions<TestsTargetsOptions>,
      "root" | "config"
    >)
  | ({ type: "testsWhy"; id?: string } & BatchedRootTsConfigOptions<TestsWhyOptions>)
  | ({
      type: "testsComment" | "testsGraph" | "testsGraphMermaid";
      id?: string;
    } & TestsPlanDocumentOptions)
  | ({ type: "lockfileDiff"; id?: string } & Omit<LockfileDiffOptions, "root">)
  | ({ type: "ciImpact"; id?: string } & BatchedRootConfigOptions<CiImpactOptions>)
  | ({ type: "ciEnv"; id?: string } & BatchedRootConfigOptions<CiEnvOptions>)
  | ({ type: "ciTopology"; id?: string } & BatchedRootConfigOptions<CiTopologyOptions>)
  | ({
      type: "impactedChecks";
      id?: string;
    } & BatchedRootTsConfigOptions<ImpactedChecksOptions>)
  | ({
      type: "infraResourceRefs";
      id?: string;
    } & BatchedRootConfigOptions<InfraResourceRefsOptions<boolean>>)
  | ({ type: "infraOutputs"; id?: string } & BatchedRootConfigOptions<InfraOutputsOptions>)
  | ({ type: "infraTestFor"; id?: string } & BatchedRootConfigOptions<InfraTestForOptions<boolean>>)
  | ({
      type: "swiftImporters" | "swiftTestTargets";
      id?: string;
    } & BatchedRootConfigOptions<SwiftOptions>)
  | ({ type: "validateMermaidMarkdown"; id?: string } & MermaidValidationOptions);

export interface AnalyzeProjectOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  filters?: string[];
  reports: AnalyzeProjectReportRequest[];
}

export type * from "./analyze-project-result-types";
