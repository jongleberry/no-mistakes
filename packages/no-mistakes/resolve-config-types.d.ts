import type { CatalogConflicts, CatalogConflictTreatment } from "./traversal-types";
import type { TestPlanFramework } from "./test-types";

export interface ResolvedConfig {
  configPath?: string | null;
  frontendApps: ResolvedFrontendApp[];
  playwright: ResolvedPlaywright;
  vitestFullSuiteTriggers: ResolvedTrigger[];
  fullSuiteTriggers: ResolvedFrameworkTriggers[];
}

export interface ResolvedFrontendApp {
  project?: string | null;
  root: string;
  routeRoot: string;
  selectorRoots: string[];
}

export interface ResolvedPlaywright {
  httpClientHelpers?: HttpClientHelper[];
  routeCoverageSources?: RouteCoverageSource[];
  coverageRoutes: boolean;
  coverageSelectors: boolean;
  frontendRoot?: string | null;
  selectorRoots: string[];
  apps: ResolvedPlaywrightApp[];
}

export interface ResolvedPlaywrightApp {
  routeCoverageSources?: RouteCoverageSource[];
  playwrightProject: string;
  project?: string | null;
  frontendRoot?: string | null;
  selectorRoots: string[];
  rewrites: ResolvedRewrite[];
  ignoreRoutes: string[];
}

export interface ResolvedRewrite {
  source: string;
  destination: string;
}

export type RouteCoverageFramework = "vitest";

export interface HttpClientHelper {
  /** Exact import specifier. */
  module: string;
  /** Use `default` for a default import. */
  export: string;
  /** Exact member name unless `function` is true. Uppercased as the HTTP verb
   * unless `methodArgument` selects the verb from the call instead. */
  method: string;
  /** Match a directly imported function instead of a member. */
  function?: boolean;
  /** Zero-based argument containing the HTTP verb. */
  methodArgument?: number;
  /** Zero-based URL argument index, defaulting to zero. */
  urlArgument?: number;
}

export interface RouteCoverageHelper {
  /** Exact repository-relative helper module or import-resolvable specifier. */
  module: string;
  export: string;
  /** An imported class instance method; omit for an imported function. */
  method?: string | null;
  urlArgument: number;
}

export interface RouteCoverageSource {
  framework: RouteCoverageFramework;
  project: string;
  include: string[];
  /** Exact canonical page route identifiers, optionally with named parameters. */
  routes: string[];
  helpers: RouteCoverageHelper[];
}

export interface RouteCoverageAttribution {
  framework: RouteCoverageFramework;
  project: string;
  declarationFile: string;
}

export interface ResolvedTrigger {
  name: string;
  paths: string[];
  targets: string[];
  /** Repository-relative test files or globs configured on this trigger. */
  tests?: string[];
  /** Effective changed-test expansion policy; present only for structured triggers. */
  includeChangedTests?: boolean;
  /** Suppress this path trigger only when a trusted changes report is supplied. */
  supersededByChanges?: boolean;
  source: "triggers" | "projects";
}

export interface ResolvedFrameworkTriggers {
  framework: TestPlanFramework;
  triggers: ResolvedTrigger[];
}

/** Select the existing resolved report or the source-level merged declarations. */
export type ConfigResolveView = "resolved" | "declared";
/** Options for `resolveConfig()`. `tsconfig` is accepted for a shared project object without effect. */
export interface ConfigResolveOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Accepted for shared project option objects; ignored by `resolveConfig()`. */
  tsconfig?: string;
  view?: ConfigResolveView;
}

/** JSON-compatible source values; omitted properties remain omitted. */
export type DeclaredConfigValue =
  | null
  | boolean
  | number
  | string
  | DeclaredConfigValue[]
  | DeclaredConfigObject;
export interface DeclaredConfigObject {
  [key: string]: DeclaredConfigValue | undefined;
}
export interface DeclaredRule extends DeclaredConfigObject {
  rule?: string;
  name?: string | null;
  reportUnusedAllowEntries?: UnusedAllowEntryPolicy;
  options?: DeclaredConfigValue;
}
/** Repository or rule-application policy for proven stale configured exception entries. */
export type UnusedAllowEntryPolicy = "advise" | "report" | "ignore";

export interface PostgresCatalogConflictAllowance extends DeclaredConfigObject {
  object: string;
  reason: string;
}

/**
 * Column shape for runtime-generated tables matching a PostgreSQL relation name.
 * Required predicates resolve column ownership and aliases on the generated name.
 * Index evidence comes from the actual relation. Missing index evidence
 * follows the UUID predicate rule's unanalyzableSql policy.
 */
export interface PostgresRuntimeTableDeclaration extends DeclaredConfigObject {
  /** Regular expression matched against the full normalized relation name. */
  pattern: string;
  /** Name of the parent or template table in the selected schema. */
  template: string;
}

export interface PostgresCatalogCheckConfig extends DeclaredConfigObject {
  schema?: string;
  sqlInclude?: string[];
  runtimeTables?: PostgresRuntimeTableDeclaration[];
  conflicts?: CatalogConflicts;
  conflictTreatment?: CatalogConflictTreatment;
  allow?: PostgresCatalogConflictAllowance[];
}

export interface DeclaredProject extends DeclaredConfigObject {
  /** Generated declaration files relative to the project root. */
  autoImportDeclarations?: string[];
}

export interface DeclaredFilesystemConfig extends DeclaredConfigObject {
  skipDirectories?: string[];
  /** Root-relative paths or globs. Imports still resolve. */
  skipFiles?: string[];
  /** Source byte limit for JavaScript, TypeScript, Java and Kotlin. Defaults to 1,000,000. Zero disables the limit. */
  maxFileSize?: number;
  /** Skip minified JavaScript. Defaults to false. */
  skipMinified?: boolean;
  /** Follow imports into tracked build-output folders (`build`, `coverage`, `dist`, `target`). Defaults to `false`. */
  followBuildOutput?: boolean;
}

/** Canonical source-level merge, before defaults, expansion, or materialization. */
export interface DeclaredConfig extends DeclaredConfigObject {
  /** Defaults to `advise`; absent literal file paths also prove staleness. */
  reportUnusedAllowEntries?: UnusedAllowEntryPolicy;
  projects?: Record<string, DeclaredProject>;
  filesystem?: DeclaredFilesystemConfig;
  rules?: DeclaredRule[];
  postgresCatalog?: PostgresCatalogCheckConfig;
}
