import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

export interface StaticCallPropertiesCallee {
  /** The function or constructor name, one identifier. */
  name: string;
  /**
   * The module specifier the name is imported from, compared as written. With
   * it, the callee is matched by what it is bound to, not by how it is spelled.
   */
  from?: string;
}

export interface StaticCallPropertiesOptions {
  /** A nonempty list of TS/JS files, relative to `root` or absolute. */
  files: [string, ...string[]];
  callees: [StaticCallPropertiesCallee, ...StaticCallPropertiesCallee[]];
  /** Zero-based position of the object argument. Defaults to 0. */
  argument?: number;
  /** Top-level properties of the object argument to report. */
  properties: [string, ...string[]];
  /** Project root. Defaults to the current working directory. */
  root?: string;
}

export type StaticCallPropertiesReason =
  | "unresolved-callee"
  | "indirect-call"
  | "spread-argument"
  | "missing-argument"
  | "imported-value"
  | "not-object-literal"
  | "missing-property"
  | "spread"
  | "computed-key"
  | "prototype"
  | "method"
  | "getter"
  | "setter"
  | "not-static-string";

/** One property of one matching call, with its value or why it is not known. */
export type StaticCallProperty = {
  file: string;
  /** Line the call or `new` expression starts on. */
  line: number;
  /** The requested callee name. */
  callee: string;
  /** The requested module, when the callee had one. */
  from?: string;
  property: string;
} & ({ value: string; reason?: never } | { reason: StaticCallPropertiesReason; value?: never });

export type StaticCallPropertiesIncompleteReason =
  | "operational-error"
  | "parse-error"
  | "missing-facts"
  | "unsupported-file";

export interface StaticCallPropertiesIncompleteFile {
  /** Root-relative requested file. */
  file: string;
  reason: StaticCallPropertiesIncompleteReason;
  message: string;
}

export interface StaticCallPropertiesResult {
  calls: StaticCallProperty[];
  /** True when `incompleteFiles` is not empty. */
  partial: boolean;
  /** Requested files that were not fully read. Their calls may be missing from `calls`. */
  incompleteFiles: StaticCallPropertiesIncompleteFile[];
}

/** Return the static property values passed to the named callees asynchronously. */
export function staticCallProperties(
  options: WithInvocationOptions<StaticCallPropertiesOptions>,
): Promise<WithInvocationResult<StaticCallPropertiesResult>>;
