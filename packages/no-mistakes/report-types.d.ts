import type {
  PlaywrightCoverageFetch,
  PlaywrightCoverageRoute,
  PlaywrightCoverageSelector,
  PlaywrightCoverageSummary,
  PlaywrightDuplicateSelector,
  PlaywrightIncompleteFiles,
} from "./playwright-report-types";

export * from "./check-report-types";
export type * from "./check-baseline-types";
export * from "./fetch-report-types";
export * from "./queue-report-types";
export * from "./react-report-types";
export type * from "./playwright-report-types";

/** Options that every Playwright report reads. */
export interface PlaywrightOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /**
   * Root spreads apply in order. Standalone reports reject an unresolved project list
   * or directory, writes or calls that can change the exported selection, and merged config arguments.
   */
  playwrightConfig?: string[];
  project?: string;
  /**
   * The `.no-mistakes.yml` `projects:` key of the frontend app to analyze.
   * Only needed when the repository configures more than one `type: nextjs`
   * project and `tests.playwright.apps.<project>.project` is not set.
   */
  app?: string;
  assertConditionalTests?: boolean;
  allowSkippedTests?: boolean;
}

/** Options for `playwrightCheck()`. */
export interface PlaywrightCheckOptions extends PlaywrightOptions {
  assertUniqueTestIds?: boolean;
  assertUniqueHtmlIds?: boolean;
}

/** Options for `playwrightTests()`. */
export interface PlaywrightTestsOptions extends PlaywrightOptions {
  files?: string[];
}

/** Options for `playwrightRelated()`. */
export interface PlaywrightRelatedOptions extends PlaywrightOptions {
  files: string[];
}

/** Playwright coverage output; matcher uncertainty is never complete coverage. */
export interface PlaywrightCoverageReport extends PlaywrightIncompleteFiles {
  /** Config-file and property-line diagnostics, omitted for fully known matchers. */
  warnings?: string[];
  /** Matches lost to an unread `baseURL` or `testIdAttribute`. They leave the exit code unchanged. */
  browserSettingWarnings?: string[];
  summary: PlaywrightCoverageSummary;
  routes: PlaywrightCoverageRoute[];
  selectors: PlaywrightCoverageSelector[];
  duplicateSelectors: PlaywrightDuplicateSelector[];
  /** Values that repeat another only if their element really gets them. */
  possibleDuplicateSelectors?: PlaywrightDuplicateSelector[];
  fetchApis: PlaywrightCoverageFetch[];
}

export interface ServerHttpCallSite {
  line: number;
  method: string;
  path: string;
}

export interface GraphEdge {
  calls?: ServerHttpCallSite[];
  from: string;
  to: string;
  kind: string;
  uncertain?: boolean;
}

/** Options that every infra query reads. */
export interface InfraOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
}

/** Options for `infraResourceRefs()`. */
export interface InfraResourceRefsOptions<Include extends boolean = false> extends InfraOptions {
  /** Return the rows and the configured Terraform paths that were skipped. */
  includeSkipped?: Include;
  /** Resource address (`<type>.<name>`). */
  address: string;
}

/** Options for `infraOutputs()`. */
export interface InfraOutputsOptions extends InfraOptions {
  /** Module directory (relative to root). */
  moduleDir: string;
}

/** Options for `infraTestFor()`. */
export interface InfraTestForOptions<Include extends boolean = false> extends InfraOptions {
  /** Return the rows and the configured Terraform paths that were skipped. */
  includeSkipped?: Include;
  /** `.tf` file (relative to root). */
  tfFile: string;
}

export interface ResourceRefRow {
  /** The referencing block's address. */
  address: string;
  /** The referencing file, relative to the root. */
  file: string;
}

export interface ModuleOutput {
  name: string;
  references: string[];
}

export interface OutputConsumer {
  output: string;
  from: string;
  file: string;
}

export interface ModuleOutputsResult {
  module: string;
  exports: ModuleOutput[];
  consumers: OutputConsumer[];
  /** Configured Terraform files excluded by filesystem policy. */
  skipped_files?: string[];
}

export interface InfraRows<Row> {
  rows: Row[];
  skipped_files: string[];
}

export interface TestForRow {
  test_file: string;
}

export interface SwiftOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** The Swift source file to query (relative to root). */
  file?: string;
}

export interface SwiftImporterRow {
  file: string;
  depth: number;
}

/** One SwiftPM or Xcode test target that transitively covers the queried Swift file. */
export interface SwiftTestTargetRow {
  /** Test target name. */
  target: string;
  /** SwiftPM package directory or Xcode `.xcodeproj`/`.xcworkspace` path, relative to repo root. */
  package: string;
  /** Command that runs this target (`swift test` for SwiftPM, `xcodebuild test` for Xcode, or `tests.swift.baseCommands`). */
  command: string;
}

/** Non-fatal diagnostic recorded while loading configured Swift/Xcode inputs. */
export interface SwiftWarning {
  type: "swift-xcode-incomplete" | "swift-manifest-incomplete";
  /** Relative path to the package folder, manifest, project, workspace, test plan, or scheme that could not be fully analyzed. */
  file: string;
  /** Line of a package manifest whose targets, dependencies or local packages could not be read. */
  line?: number;
  message: string;
}

/** Structured result for `swiftImporters()`. */
export interface SwiftImportersReport {
  importers: SwiftImporterRow[];
  warnings: SwiftWarning[];
}

/** Structured result for `swiftTestTargets()`. */
export interface SwiftTestTargetsReport {
  testTargets: SwiftTestTargetRow[];
  warnings: SwiftWarning[];
}

export type ServerRouteFramework =
  | "astro"
  | "sveltekit"
  | "api-server"
  | "bun"
  | "express"
  | "fastify"
  | "hono"
  | "koa-path-match"
  | "koa-router"
  | "nestjs"
  | "nextjs"
  | "heuristic"
  | "remix"
  | "tanstack-start";

export interface ServerRoute {
  file: string;
  /** For a Hono constructor chain, the line of the registration method. */
  line: number;
  method: string;
  route: string;
  rawPath: string;
  /** Includes keys read by local Hono createMiddleware callbacks passed to the route. */
  queryParams: string[];
  framework: ServerRouteFramework;
}

export interface ServerRoutesReport {
  summary: {
    totalRoutes: number;
    totalFiles: number;
    dynamicRoutes: number;
  };
  routes: ServerRoute[];
  edges: unknown[];
  diagnostics: unknown[];
}
