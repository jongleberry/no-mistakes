import type { CompactStringLiteralsResult, JsonOutputFormat } from "./compact-json-types";
import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";

export interface StringLiteralsOptions {
  /** A nonempty list of TS/JS files, relative to `root` or absolute. */
  files: [string, ...string[]];
  /**
   * Keep only values this Rust regular expression matches whole, as if written
   * between `\A(?:` and `)\z`. An empty or invalid pattern rejects the call.
   */
  pattern?: string;
  /**
   * Keep only values that start with one of these. With `pattern`, a value must
   * satisfy both. An empty string rejects the call.
   */
  prefixes?: string[];
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Output JSON shape. Defaults to `"json"`. */
  format?: JsonOutputFormat;
}

export interface StringLiteral {
  file: string;
  line: number;
  /** The value the program sees, with escapes decoded. */
  value: string;
}

export type StringLiteralsIncompleteReason =
  | "operational-error"
  | "parse-error"
  | "missing-facts"
  | "unsupported-file";

export interface StringLiteralsIncompleteFile {
  /** Root-relative requested file. */
  file: string;
  reason: StringLiteralsIncompleteReason;
  message: string;
}

export interface StringLiteralsResult {
  literals: StringLiteral[];
  /** True when `incompleteFiles` is not empty. */
  partial: boolean;
  /** Requested files that were not fully read. Their values may be missing from `literals`. */
  incompleteFiles: StringLiteralsIncompleteFile[];
}

/** Return the static string values in the given TS/JS files asynchronously. */
export function stringLiterals(
  options: WithInvocationOptions<StringLiteralsOptions & { format: "compact-json" }>,
): Promise<WithInvocationResult<CompactStringLiteralsResult>>;
export function stringLiterals(
  options: WithInvocationOptions<StringLiteralsOptions & { format?: "json" }>,
): Promise<WithInvocationResult<StringLiteralsResult>>;
