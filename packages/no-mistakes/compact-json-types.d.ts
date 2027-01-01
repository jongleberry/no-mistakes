import type { FlowNode } from "./flow-types";
import type { ImportResolutionStatus, ResolveCheckIgnoredBy } from "./query-types";
import type { StringLiteralsIncompleteFile } from "./string-literal-types";
import type { TestPlan } from "./test-plan-result-types";
import type { TestExecutionTarget } from "./test-plan-result-types";

/** JSON wire format for commands supporting opt-in compact JSON. */
export type JsonOutputFormat = "json" | "compact-json";

/** Preserve each option union member when selecting compact output. */
export type CompactJsonOptions<T> = T extends unknown
  ? Omit<T, "format"> & { format: "compact-json" }
  : never;

/** Schema version emitted in `compactVersion` for compact JSON v1 payloads. */
export type CompactJsonVersion = 1;

export interface CompactStringLiteralItem {
  line: number;
  /** The value the program sees, with escapes decoded. */
  value: string;
}

/** Consecutive run of static string literals belonging to one file. */
export interface CompactStringLiteralGroup {
  file: string;
  items: CompactStringLiteralItem[];
}

export interface CompactStringLiteralsResult {
  compactVersion: CompactJsonVersion;
  literals: CompactStringLiteralGroup[];
  /** True when `incompleteFiles` is not empty. */
  partial: boolean;
  /** Requested files that were not fully read. Their values may be missing from `literals`. */
  incompleteFiles: StringLiteralsIncompleteFile[];
}

export interface CompactFlowEdge {
  /** Zero-based index into `nodes`. */
  from: number;
  /** Zero-based index into `nodes`. */
  to: number;
  kind: string;
}

export interface CompactFlowReport {
  compactVersion: CompactJsonVersion;
  root: string;
  target: string;
  nodes: FlowNode[];
  edges: CompactFlowEdge[];
}

export interface CompactResolveCheckImport {
  specifier: string;
  kind: "static" | "type" | "dynamic" | "require" | "require-resolve" | "url";
  status: ImportResolutionStatus;
  resolved?: string;
  /** Defaults to `false` when omitted. */
  computed?: boolean;
  ignoredBy?: ResolveCheckIgnoredBy;
}

export interface CompactResolveCheckWarning {
  type: "ambient-declaration-incomplete";
  /** Omitted when `messages[type]` supplies the template for this warning. */
  message?: string;
  /** Root-relative path of the file, directory, or tsconfig that left ambient discovery incomplete. */
  file: string;
}

export interface CompactResolveCheckRow {
  file: string;
  allResolve: boolean;
  imports: CompactResolveCheckImport[];
  /** Defaults to `[]` when omitted. */
  unresolved?: string[];
  warnings?: CompactResolveCheckWarning[];
}

export interface CompactResolveCheckResult extends CompactResolveCheckRow {
  compactVersion: CompactJsonVersion;
  /** Keep an inline message. Otherwise use messages[type], replacing every
   * `{file}` with the row's file and `line {line}` with `line <line>` when present. */
  messages?: Record<string, string>;
}

export interface CompactResolveCheckBatchResult {
  compactVersion: CompactJsonVersion;
  allResolve: boolean;
  /** Defaults to `[]` when omitted. */
  unresolvedFiles?: string[];
  results: CompactResolveCheckRow[];
}

export interface CompactTestPlanWarning {
  type: string;
  /** Omitted when `messages[type]` supplies the template for this warning. */
  message?: string;
  file: string;
  line?: number;
}

export interface CompactTestPlan extends Omit<TestPlan, "warnings"> {
  compactVersion: CompactJsonVersion;
  warnings: CompactTestPlanWarning[];
  /** Keep an inline message. Otherwise use messages[type], replacing every
   * `{file}` with the row's file and `line {line}` with `line <line>` when present. */
  messages?: Record<string, string>;
}

export interface CompactTargetWarning {
  type: string;
  /** Omitted when `messages[type]` supplies the template for this warning. */
  message?: string;
  file: string;
}

export interface CompactTestTargetRow {
  testFile: string;
  targets: TestExecutionTarget[];
}

export interface CompactTestsTargetsReport {
  compactVersion: CompactJsonVersion;
  framework: string;
  tests: CompactTestTargetRow[];
  warnings: CompactTargetWarning[];
  /** Keep an inline message. Otherwise use messages[type], replacing every
   * `{file}` with the row's file and `line {line}` with `line <line>` when present. */
  messages?: Record<string, string>;
}
