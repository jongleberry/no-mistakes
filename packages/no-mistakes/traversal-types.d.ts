import type { TsConfigDiagnostic, TsConfigProvenance } from "./traversal-diagnostics";
import type { ProjectScopeOptions } from "./project-option-types";
export type * from "./traversal-diagnostics";
export type * from "./project-option-types";

export type Relationship =
  | "call"
  /** Includes direct callbacks in defaults selected by omission or undefined. */
  | "assertion-owner"
  | "import"
  | "import-static"
  | "import-dynamic"
  | "import-type"
  | "import-require"
  | "route-import"
  | "workspace"
  | "emitted-output"
  | "package"
  | "test"
  | "route"
  | "queue"
  | "md"
  | "ci"
  | "workflow"
  | "workflow-job"
  | "workflow-step"
  | "workflow-needs"
  | "workflow-uses"
  | "workflow-run"
  | "workflow-artifact"
  /**
   * Static HTTP client relationship. Configured language clients accept
   * root-relative paths and HTTP(S) loopback URLs. Both HTTP and route edges
   * include registrations on configured parameters passed an Express app
   * by a same-file function declaration or `this` method call.
   */
  | "http"
  | "process"
  | "asset"
  | "react"
  | "dotnet"
  | "swift"
  | "terraform"
  | "python"
  | "go"
  | "rust"
  | "ruby"
  | "php"
  | "java"
  | "kotlin"
  | "elixir"
  | "dart"
  | "resource"
  | "generated-source"
  | "angular-file-replacement"
  | "trpc"
  | "all";

export interface TraverseOptions {
  files: Array<string | SymbolEntrypoint>;
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  depth?: number;
  filters?: string[];
  targetModules?: string[];
  tests?: string[];
  relationships?: Relationship[];
  includeSymbols?: boolean;
}

export type {
  DependencyBoundOptions,
  ImportClosureResult,
  TraverseGraphOptions,
  TraversePathsOptions,
  TraverseProjection,
} from "./import-closure-types";

export type ImportRole = "compiler" | "runtime";

export interface DependencyFile {
  path?: string;
  file?: string;
  symbol?: string;
  queueFile?: string;
  /** Queue name, only where two queues of `queueFile` share this job name. */
  queueName?: string;
  /** Workflow file for a virtual GitHub Actions job or step node. */
  workflowFile?: string;
  /** GitHub Actions job identifier for a virtual workflow job or step node. */
  job?: string;
  /** Zero-based step index for a virtual GitHub Actions workflow step node. */
  step?: number;
  /** Router file for a virtual tRPC procedure node. */
  routerFile?: string;
  /** Dotted procedure path for a virtual tRPC procedure node (`user.get`). */
  procedure?: string;
  module?: string;
  depth: number;
  via?: string[];
  /** Which projection(s) reached this file: the TypeScript compiler, runtime (loaded or referenced by path), or both. Symbol queries describe the whole file pair. */
  roles?: ImportRole[];
  /** True when every shortest-depth path reaching this file traverses an uncertain route or HTTP match. */
  uncertain?: boolean;
}

export interface SymbolEntrypoint {
  file: string;
  symbol?: string;
}

export interface DependencyResult {
  roots: string[];
  /** Includes referenced JSON modules in tracked fixtures. */
  files: DependencyFile[];
  diagnostics: TsConfigDiagnostic[];
  tsconfig_provenance: TsConfigProvenance[];
}

export type ExportKind =
  | "function"
  | "class"
  | "const"
  | "let"
  | "var"
  | "type"
  | "interface"
  | "enum"
  | "default"
  | "re-export"
  | "struct"
  | "module"
  | "macro"
  | "property"
  | "delegate";

export type SymbolsMode = "list" | "signature-impact";
export type SymbolsInclude = "exports" | "imports" | "both";

/** Options for `symbols()` in list mode. `config` is accepted for a shared project object; only signature-impact mode reads it. */
export interface SymbolsListOptions extends ProjectScopeOptions {
  files: string[];
  mode?: "list";
  kinds?: ExportKind[];
  include?: SymbolsInclude;
  /** Only for `mode: "signature-impact"`. */
  symbol?: never;
}

/** Options for `symbols()` in signature-impact mode. */
export interface SymbolsSignatureImpactOptions extends ProjectScopeOptions {
  files: string[];
  mode: "signature-impact";
  symbol: string;
  /** Only for list mode. */
  kinds?: never;
  /** Only for list mode. */
  include?: never;
}

export type SymbolsOptions = SymbolsListOptions | SymbolsSignatureImpactOptions;

export type {
  SymbolExport,
  UnanalyzedFile,
  SymbolImport,
  SymbolFile,
  SymbolsResult,
  SignatureImpactCaller,
  SignatureImpactLocation,
  SignatureImpactResult,
  SignatureImpactTest,
  SignatureImpactWarning,
} from "./symbol-traversal-types";

export type TraversalDirection = "deps" | "dependents" | "both";

/** Analysis effort for configured rules. `max` preserves the current analysis. */
export type Effort = "low" | "max";

/** Policy for uncertain rule inputs. `error` reports unresolved PostgreSQL replay gaps for selected queries and schema checks. */
export type Unanalyzable = "report" | "advise" | "ignore" | "error";

/** YAML options for the opt-in playwright-consistent-component-attribute rule. */
export interface PlaywrightConsistentComponentAttributeOptions {
  canonicalAttribute?: string;
  selectorAttributes?: string[];
  unanalyzable?: Unanalyzable;
}

/** Declared rule family accepted in `group:<name>` check selectors. */
export type CheckRuleGroup =
  | "csharp"
  | "docs"
  | "dynamodb"
  | "github-actions"
  | "http"
  | "nextjs"
  | "packages"
  | "playwright"
  | "postgres"
  | "queues"
  | "react"
  | "repository"
  | "rust"
  | "shell"
  | "swift"
  | "terraform"
  | "testing"
  | "typescript";

/** Requirement token accepted in `requires:<requirement>` check selectors. */
export type CheckRuleRequirement = "schemaCatalogPath";

/** Rule selector for `check`: a registered rule ID, `group:<name>`, or `requires:<requirement>`. */
export type CheckRuleSelector =
  | `group:${CheckRuleGroup}`
  | `requires:${CheckRuleRequirement}`
  | (string & {});
export type CatalogConflicts = "warn" | "error";
export type CatalogConflictTreatment = "skip" | "both" | "sql" | "database";

export interface CheckOptions extends ProjectScopeOptions {
  /** Nonempty paths for a partial check of one-file rules. Relative to root. */
  files?: string[];
  /**
   * Merge-base ref for shrink-only allow lists. Same as `check --base`.
   * A missing base or an unreadable base config fails the check before findings.
   */
  base?: string;
  /** Environment variable containing a PostgreSQL connection string. */
  connectionEnv?: string;
  /**
   * Severity of catalog conflicts, defaulting to warn. Proven table column
   * domains are compared by schema, name, and scalar or array form.
   * Conflicting schema bindings for the same unqualified type in one
   * CREATE TABLE or ALTER TABLE statement report a dataType conflict on each affected column.
   * View comparisons distinguish SQL value expressions from quoted columns.
   * Sort aliases resolve against the outputs of their own query, including nested CTEs.
   */
  catalogConflicts?: CatalogConflicts;
  /** Fact sources retained for conflicts; defaults to sql (proven migration facts). */
  catalogConflictTreatment?: CatalogConflictTreatment;
  /** Include ordered phase and rule timings in the check report. */
  timings?: boolean;
  /** Override configured rule effort for this check invocation. Defaults to `max`. */
  effort?: Effort;
  /** Run only configured rules matching at least one selector (rule ID, `group:<name>`, or `requires:<requirement>`). */
  only?: CheckRuleSelector[];
  /** Skip configured rules matching any selector; takes precedence over `only`. */
  skip?: CheckRuleSelector[];
  /** Add deterministic accounting for findings hidden by no-mistakes directives. */
  includeSuppressed?: boolean;
  /** Add declared config evidence; absent slots never imply SDK defaults. */
  includeRunnerConfigDeadlines?: boolean;
  /** Include per-obligation SQL proof and residual uncertainty in the check report. */
  includeSqlVerdicts?: boolean;
}

export interface WriteCheckBaselineOptions extends CheckOptions {
  /** Updating a baseline requires a full project check. */
  files?: never;
  /** Accept grown counts when rewriting an existing tracked baseline. */
  allowGrowth?: boolean;
}
