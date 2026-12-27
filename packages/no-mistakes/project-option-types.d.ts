import type { TraversalDirection } from "./traversal-types";

/** The project that a query analyzes. */
export interface ProjectScopeOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
}

/** Options for `queues()` and `serverRoutes()`. */
export interface ProjectOptions extends ProjectScopeOptions {
  /** Globs, relative to `root`, that limit the reported source files. */
  filters?: string[];
}

/** `files` and `roots` name the same input; a query reads both. */
export interface ProjectFilesOptions extends ProjectOptions {
  /** Paths relative to `root` or absolute. */
  files?: string[];
  /** Older name of `files`. */
  roots?: string[];
}

/** Options for `queueEdges()`. */
export interface QueueEdgesOptions extends ProjectFilesOptions {
  /** Defaults to 1 with `files` or `roots`, and to every edge without them. */
  depth?: number;
}

/** Options for `queueRelated()`. */
export type QueueRelatedOptions = ProjectOptions & { direction?: TraversalDirection } & (
    | { files: [string, ...string[]]; roots?: string[] }
    | { files?: string[]; roots: [string, ...string[]] }
  );

/** Options for `queueCheck()`. */
export interface QueueCheckOptions extends ProjectOptions {
  /** Return `{ findings, diagnostics }` instead of a bare findings array. */
  includeDiagnostics?: boolean;
}

/** Include the server analysis warnings alongside the selected rows. */
export interface ServerRouteDiagnosticsOptions {
  includeDiagnostics?: boolean;
}

/** Options for `serverRouteList()`. */
export type ServerRouteListOptions = ProjectFilesOptions & ServerRouteDiagnosticsOptions;

/** Options for `serverContracts()`. */
export type ServerContractsOptions = ProjectFilesOptions;

/** Options for `serverRouteEdges()`. */
export interface ServerRouteEdgesOptions
  extends ProjectFilesOptions, ServerRouteDiagnosticsOptions {
  /** Defaults to 1 with `files` or `roots`, and to every edge without them. */
  depth?: number;
}

/** Options for `serverRouteRelated()`. */
export type ServerRouteRelatedOptions = ProjectOptions &
  ServerRouteDiagnosticsOptions & { direction?: TraversalDirection } & (
    | { files: string[]; roots?: string[] }
    | { files?: string[]; roots: string[] }
  );

/**
 * Options for `reactAnalyze()`.
 * Passing `tsconfig` forces one tsconfig for every import; a missing or invalid file rejects the call.
 */
export interface ReactAnalyzeOptions extends ProjectScopeOptions {
  /** Paths relative to `root` or absolute. `targets` and `files` name the same input. */
  targets?: string[];
  files?: string[];
  /**
   * Return an object with `incompleteFiles` instead of a bare array:
   * `{ components }` from `reactAnalyze`, `{ findings }` from `reactCheck`.
   */
  includeDiagnostics?: boolean;
}

/** Options for `reactCheck()`. */
export interface ReactCheckOptions extends ReactAnalyzeOptions {
  assertNoFetch?: boolean;
}

/**
 * Options for `reactUsages()`.
 * Passing `tsconfig` forces one tsconfig for every import; a missing or invalid file rejects the call.
 */
export interface ReactUsagesOptions extends ProjectScopeOptions {
  /** Paths relative to `root` or absolute. `targets` and `files` name the same input. */
  targets?: string[];
  files?: string[];
  /** Target component (`path` or `path#Symbol`). */
  target: string;
  /** `--include` spec: comma-separated `stories,tests,props`. */
  include?: string;
}
