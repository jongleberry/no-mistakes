export interface QueryFileOptions {
  /** File to query, relative to `root` or absolute. */
  file: string;
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
}

export interface ImportersOptions extends QueryFileOptions {
  /** Also compute the transitive impacted-test set (builds the dependency graph). */
  tests?: boolean;
}

export interface ImportersTestImpact {
  tests: string[];
  count: number;
}

/** A recorded gap in the prepared reverse-query source inventory. */
export type QueryIncompleteReason =
  | "operational-error"
  | "parse-error"
  | "component-resource-gap"
  | "missing-facts"
  | "missing-symbols"
  | "computed-created-require"
  | "incomplete-cjs-exports"
  | "computed-import"
  | "jsdoc-import"
  | "unknown-types-version"
  | "unread-include"
  | "unresolved-glob"
  | "unproven-python-receiver"
  | "build-output-imports-skipped";

export interface QueryIncompleteFile {
  /** Root-relative candidate path; relevance can be unknown when imports are missing. */
  file: string;
  reason: QueryIncompleteReason;
  message: string;
  /** One-based source line when the gap is tied to a call or statement. */
  line?: number;
}

export interface QueryDiagnostics {
  /** Recorded collection gaps exist. False does not guarantee exhaustive references. */
  partial: boolean;
  incompleteFiles: QueryIncompleteFile[];
}

export interface ImportersResult extends QueryDiagnostics {
  file: string;
  /** Includes literal module loads and TypeScript import expressions, even without a binding. */
  directImporters: string[];
  /** Number of files in `directImporters`, including files that only import types or re-export. */
  dependentsCount: number;
  testImpact?: ImportersTestImpact;
}

export interface ExportsOfOptions extends QueryFileOptions {
  /** Skip the reverse import scan; only list exports. */
  noImporters?: boolean;
}

export interface ExportRowResult {
  name: string;
  kind: string;
  line: number;
  /** Resolved re-export target, root-relative. Only present for re-exports. */
  resolved?: string;
  importers: string[];
}

export interface ExportsOfResult {
  file: string;
  exports: ExportRowResult[];
  /** Omitted with noImporters because the reverse scan was not requested. */
  partial?: boolean;
  /** Omitted with noImporters. */
  incompleteFiles?: QueryIncompleteFile[];
}

export interface DeadExportsOptions extends QueryFileOptions {
  /** Specific export names to check. Defaults to every export of the file. */
  names?: string[];
}

export type DeadExportReason =
  | "vscode-extension"
  | "wxt-background"
  | "next-page"
  | "next-config"
  | "next-route"
  | "next-layout"
  | "next-component"
  | "next-metadata"
  | "next-instrumentation"
  | "next-instrumentation-client"
  | "next-middleware"
  | "next-proxy"
  | "next-mdx-components"
  | "playwright-config"
  | "commitlint-config"
  | "dependency-cruiser-config"
  | "react-router-route"
  | "react-router-root"
  | "react-router-server-entry"
  | "react-router-unknown"
  | "tanstack-route"
  | "tanstack-start-entry"
  | "sveltekit-route"
  | "astro-endpoint"
  | "astro-content"
  | "vite-config"
  | "vitest-config"
  | "storybook-config"
  | "storybook-preview"
  | "storybook-story"
  | "angular-file-replacement"
  | "angular-server"
  | "go-interface"
  | "go-test"
  | "csharp-extension"
  | "csharp-override"
  | "swift-codable"
  | "swift-override"
  | "swift-protocol"
  | "csharp-interface"
  | "unresolved-base"
  | "same-file";

export interface DeadExportResult {
  name: string;
  referenced: boolean;
  /** Includes imports from reachable Vue, Svelte, Astro, and MDX scripts. */
  importerCount: number;
  /** Implicit use, or a possible use when uncertain. Excluded from anyDead. */
  reason?: DeadExportReason;
  /** Other retention reasons when an extension check overlaps a framework check. */
  additionalReasons?: DeadExportReason[];
  /** A use cannot be ruled out. Excluded from anyDead. */
  uncertain?: boolean;
  /** Set when the file is a declared generated output or carries a recognized generator header marker. Does not change anyDead or exit status. */
  generated?: boolean;
}

export interface DeadExportsResult extends QueryDiagnostics {
  file: string;
  /** Set when the file is a declared generated output or carries a recognized generator header marker. Does not change anyDead or exit status. */
  generated?: boolean;
  results: DeadExportResult[];
  anyDead: boolean;
}

export interface CallSitesOptions extends QueryFileOptions {
  /** Exported callable to resolve through namespaces, static lexical aliases, and barrels. */
  exportName: string;
}

export type ArgShape =
  | "string"
  | "number"
  | "boolean"
  | "null"
  | "identifier"
  | "object"
  | "array"
  | "arrow"
  | "call"
  | "spread"
  | "other";

export interface CallSite {
  file: string;
  line: number;
  /** Enclosing named function, when determinable. */
  caller?: string;
  argCount: number;
  hasSpread: boolean;
  args: ArgShape[];
  /** A name reference with empty argument fields gives no evidence about call arity. */
  referenceOnly?: boolean;
  /** The receiver may resolve to this member. */
  possible?: boolean;
}

export interface CallSitesResult extends QueryDiagnostics {
  ambiguous?: boolean;
  candidates?: import("./signature-impact-types").RustSymbolCandidate[];
  file: string;
  export: string;
  callSites: CallSite[];
}

export type ResolveCheckOptions = QueryFileOptions & {
  files?: never;
  /** Output JSON shape. Defaults to `"json"`. */
  format?: "json";
};

/** Batch form of `resolveCheck`; `files` always returns the batch schema. */
export interface ResolveCheckFilesOptions {
  /** A nonempty list of TS/JS files to check. */
  files: [string, ...string[]];
  /** Mutually exclusive with `files`. */
  file?: never;
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  /** Output JSON shape. Defaults to `"json"`. */
  format?: "json";
}

/**
 * `unknown` covers an unconfirmed URL target or a compiler-dependent declaration.
 * It also covers exported aliases whose runtime use depends on symbol information.
 * `ignored` identifies a Git-ignored target and does not fail the check.
 */
export type ImportResolutionStatus = "resolved" | "unresolved" | "external" | "unknown" | "ignored";

/** The ignored file behind an `ignored` row, and the ignore rule that Git reports for it. */
export interface ResolveCheckIgnoredBy {
  /** Root-relative path of the ignored file, which a fresh checkout may not have. */
  path: string;
  /** The ignore file, relative to the repository root, or absolute for a global one. */
  source: string;
  /** Line of the rule in `source`. */
  line: number;
  /** The rule as written. */
  pattern: string;
}

export interface ResolveCheckImport {
  specifier: string;
  /** `url` is a literal `new URL("./file", import.meta.url)`; the path can also name an alias or a package. */
  kind: "static" | "type" | "dynamic" | "require" | "require-resolve" | "url";
  status: ImportResolutionStatus;
  /** Root-relative resolved target, when the import resolves locally. */
  resolved?: string;
  /**
   * Root-relative file the TypeScript compiler reads for this import.
   * `null` when TypeScript module resolution was checked and found no physical file
   * (for example a raw query or stylesheet asset backed only by `declare module`).
   * Omitted when TypeScript module resolution does not apply or the target is external.
   * An unresolved or unknown row can still carry a declaration file that TypeScript selected.
   */
  compilerTarget?: string | null;
  /**
   * Root-relative file loaded or referenced by path at runtime, when known locally.
   * require.resolve() and URL rows can name a path even when no code loads the file.
   * Erased imports and bundler-only transformations have no runtime target.
   */
  runtimeTarget?: string;
  /**
   * `true` when the specifier is not a string literal or empty template
   * (`import(\`./${name}\`)`, `import(moduleName)`, `require(name)`).
   * Computed imports are always `unresolved`.
   */
  computed: boolean;
  /** Present only when `status` is `ignored`. */
  ignoredBy?: ResolveCheckIgnoredBy;
}

/**
 * Structured warning emitted when ambient module discovery could not fully
 * inspect part of a tsconfig's scope.
 */
export interface ResolveCheckWarning {
  type: "ambient-declaration-incomplete";
  /** Root-relative path of the file, directory, or tsconfig that left ambient discovery incomplete. */
  file: string;
  message: string;
}

export interface ResolveCheckResult {
  file: string;
  allResolve: boolean;
  imports: ResolveCheckImport[];
  unresolved: string[];
  warnings?: ResolveCheckWarning[];
}

export interface ResolveCheckBatchResult {
  allResolve: boolean;
  unresolvedFiles: string[];
  results: ResolveCheckResult[];
}
