import type { Unanalyzable } from "./traversal-types";

/** Folder-scoped cyclomatic complexity cap (first matching glob wins). */
export interface ComplexityFolderThreshold {
  /** Repository-relative glob patterns selecting files for this threshold. */
  paths: string[];
  /** Maximum allowed cyclomatic complexity for functions in matched files. */
  max?: number;
  /** Maximum sum of all function scores. Supply max, fileMax, or both. */
  fileMax?: number;
}

/** One grandfathered function or file ceiling in a complexity baseline or inline `exceptions` list. */
export interface ComplexityBaselineEntry {
  /** Normalized repository-relative slash path to the file. */
  file: string;
  /** Function or method name, or `<file>` for the total. */
  symbol: string;
  /** Maximum allowed cyclomatic complexity for this symbol. */
  max: number;
  /** Optional justification for keeping this baseline exception. */
  reason?: string;
}

/** Committed baseline JSON document for the `complexity` rule (`version: 1`). */
export interface ComplexityBaseline {
  version: 1;
  entries: ComplexityBaselineEntry[];
}

/** Options for the opt-in `complexity` check rule. */
export interface ComplexityRuleOptions {
  /** Default maximum cyclomatic complexity per function (default: `15`). */
  max?: number;
  /** Optional positive complexity ceiling per fully analyzed file. */
  fileMax?: number;
  /** First matching override for each limit wins independently. */
  thresholds?: ComplexityFolderThreshold[];
  /** Repository-relative path to a committed complexity baseline JSON file. */
  baselineFile?: string;
  /** Inline function or file baseline exceptions. */
  exceptions?: ComplexityBaselineEntry[];
  /** Count TS/JS optional chaining (`?.`) as a decision point (default: `false`). */
  countOptionalChaining?: boolean;
  /** Policy for files that fail to read or parse (default: `"report"`). */
  unanalyzable?: Unanalyzable;
}

/** Per-function cyclomatic complexity record aligned with 1-based source line spans. */
export interface FunctionComplexity {
  file: string;
  name: string;
  startLine: number;
  endLine: number;
  complexity: number;
}

/** Source file that could not be read or parsed during complexity collection. */
export interface ComplexityUnanalyzableFile {
  file: string;
  reason: string;
}

/** Options for the asynchronous `complexity()` programmatic API. */
export interface ComplexityOptions {
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Explicit files to analyze; when omitted, discovers repository files. */
  files?: string[];
  /** Optional repository-relative include globs. */
  include?: string[];
  /** Optional repository-relative exclude globs. */
  exclude?: string[];
  /** Count TS/JS optional chaining (`?.`) as a decision point (default: `false`). */
  countOptionalChaining?: boolean;
}

/** Structured report returned by the asynchronous `complexity()` programmatic API. */
export interface ComplexityReport {
  filesAnalyzed: number;
  functions: FunctionComplexity[];
  unanalyzable: ComplexityUnanalyzableFile[];
}
