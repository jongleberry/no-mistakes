import type { TypeScriptModulesOptions, TypeScriptModulesReport } from "./typescript-module-types";
import type {
  PostgresCatalog,
  PostgresCatalogMarkdownOptions,
  PostgresCatalogOptions,
  PostgresCompleteCatalog,
  PostgresOrderingCatalog,
} from "./postgres-catalog-types";
// CI, configuration, impacted-checks, data-flow, infra, and Swift API declarations, split
// out of `index.d.ts` to stay under the 200-line file limit.

import type {
  ConfigResolveOptions,
  DeclaredConfig,
  ResolvedConfig,
  CiEnvOptions,
  CiEnvReport,
  CiImpactOptions,
  CiImpactReport,
  CiTopologyOptions,
  CiTopologyMermaidOptions,
  CiTopologyImpactOptions,
  CiTopologyImpactReport,
  DataPwOptions,
  DataPwReport,
  EffectsOptions,
  EffectsReport,
  ImpactedChecksOptions,
  ImpactedChecksReport,
  InfraOutputsOptions,
  InfraRows,
  InfraResourceRefsOptions,
  InfraTestForOptions,
  LockfileDiffEntry,
  LockfileDiffOptions,
  LockfileDiffReportOptions,
  LockfileDiffReport,
  ModuleOutputsResult,
  RegistryExtensionOptions,
  RegistryExtensionReport,
  ResourceRefRow,
  RscCallersOptions,
  RscCallersReport,
  SwiftImportersReport,
  SwiftOptions,
  SwiftTestTargetsReport,
  TestForRow,
  TestAuditReport,
  TestsAuditOptions,
  WithInvocationOptions,
  WithInvocationResult,
  WorkflowTopology,
  WorkflowTopologyIndex,
} from "./types";

export function lockfileDiff(
  options: WithInvocationOptions<LockfileDiffReportOptions>,
): Promise<WithInvocationResult<LockfileDiffReport>>;
export function lockfileDiff(
  options: WithInvocationOptions<LockfileDiffOptions & { includeWarnings?: false }>,
): Promise<LockfileDiffEntry[]>;
export function ciImpact(
  options: WithInvocationOptions<CiImpactOptions>,
): Promise<WithInvocationResult<CiImpactReport>>;
export function ciEnv(
  options: WithInvocationOptions<CiEnvOptions>,
): Promise<WithInvocationResult<CiEnvReport>>;
export function ciTopology(
  options: WithInvocationOptions<CiTopologyMermaidOptions>,
): Promise<string>;
export function ciTopology(
  options?: WithInvocationOptions<CiTopologyOptions & { format?: "json" }>,
): Promise<WithInvocationResult<WorkflowTopology>>;
export function ciTopologyImpact(
  options: WithInvocationOptions<CiTopologyImpactOptions>,
): Promise<WithInvocationResult<CiTopologyImpactReport>>;
/** Builds a query index over a `ciTopology()` result. Pure JS — never crosses the N-API boundary. */
export function createWorkflowTopologyIndex(topology: WorkflowTopology): WorkflowTopologyIndex;
export function impactedChecks(
  options: WithInvocationOptions<ImpactedChecksOptions>,
): Promise<WithInvocationResult<ImpactedChecksReport>>;
export function dataPw(
  options: WithInvocationOptions<DataPwOptions>,
): Promise<WithInvocationResult<DataPwReport>>;
export function effects(
  options: WithInvocationOptions<EffectsOptions>,
): Promise<WithInvocationResult<EffectsReport>>;
export function rscCallers(
  options: WithInvocationOptions<RscCallersOptions>,
): Promise<WithInvocationResult<RscCallersReport>>;
export function registryExtension(
  options: WithInvocationOptions<RegistryExtensionOptions>,
): Promise<WithInvocationResult<RegistryExtensionReport>>;
export function infraResourceRefs<Include extends boolean = false>(
  options: WithInvocationOptions<InfraResourceRefsOptions<Include>>,
): Promise<
  Include extends true ? WithInvocationResult<InfraRows<ResourceRefRow>> : ResourceRefRow[]
>;
export function infraOutputs(
  options: WithInvocationOptions<InfraOutputsOptions>,
): Promise<WithInvocationResult<ModuleOutputsResult>>;
export function infraTestFor<Include extends boolean = false>(
  options: WithInvocationOptions<InfraTestForOptions<Include>>,
): Promise<Include extends true ? WithInvocationResult<InfraRows<TestForRow>> : TestForRow[]>;
export function swiftImporters(
  options: WithInvocationOptions<SwiftOptions & { file: string }>,
): Promise<WithInvocationResult<SwiftImportersReport>>;
export function swiftTestTargets(
  options: WithInvocationOptions<SwiftOptions & { file: string }>,
): Promise<WithInvocationResult<SwiftTestTargetsReport>>;
export function version(): Promise<string>;

export function testsAudit(
  options: WithInvocationOptions<TestsAuditOptions>,
): Promise<WithInvocationResult<TestAuditReport>>;

/**
 * Observe committed PostgreSQL metadata in a read-only transaction and return the catalog that
 * `schemaCatalogPath` reads. Requires psql. `coverage: "ordering"` returns only the ordering facts.
 */
export function generatePostgresCatalog(
  options: WithInvocationOptions<PostgresCatalogOptions & { coverage: "ordering" }>,
): Promise<WithInvocationResult<PostgresOrderingCatalog>>;
export function generatePostgresCatalog(
  options: WithInvocationOptions<PostgresCatalogOptions & { coverage?: "complete" }>,
): Promise<WithInvocationResult<PostgresCompleteCatalog>>;
export function generatePostgresCatalog(
  options: WithInvocationOptions<PostgresCatalogOptions>,
): Promise<WithInvocationResult<PostgresCatalog>>;
export function generatePostgresCatalog(
  options: WithInvocationOptions<PostgresCatalogMarkdownOptions>,
): Promise<string>;
export function generatePostgresCatalog(
  options: WithInvocationOptions<PostgresCatalogOptions | PostgresCatalogMarkdownOptions>,
): Promise<WithInvocationResult<PostgresCatalog> | string>;

export function analyzeTypeScriptModules(
  options: WithInvocationOptions<TypeScriptModulesOptions>,
): Promise<WithInvocationResult<TypeScriptModulesReport>>;

/** Read-only report of the machine-wide invocation lock; never waits and takes no lock. */
export function lockStatus(): Promise<import("./invocation-types").LockStatus>;

/** The bundled agent skills with their descriptions; reads no repository and takes no lock. */
export function listSkills(): Promise<import("./skill-types").SkillList>;
/** One bundled skill's full SKILL.md text; rejects with the valid names for an unknown name. */
export function getSkill(
  options: import("./skill-types").GetSkillOptions,
): Promise<import("./skill-types").SkillDocument>;

export function resolveConfig(
  options: WithInvocationOptions<ConfigResolveOptions & { view: "declared" }>,
): Promise<WithInvocationResult<DeclaredConfig>>;
export function resolveConfig(
  options?: WithInvocationOptions<ConfigResolveOptions & { view?: "resolved" }>,
): Promise<WithInvocationResult<ResolvedConfig>>;
export function resolveConfig(
  options: WithInvocationOptions<ConfigResolveOptions>,
): Promise<WithInvocationResult<ResolvedConfig | DeclaredConfig>>;
