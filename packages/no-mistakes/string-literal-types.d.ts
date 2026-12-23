import type { WithInvocationOptions, WithInvocationResult } from "./invocation-types";
import type { QueryDiagnostics } from "./query-types";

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
}

export interface StringLiteral {
  file: string;
  line: number;
  /** The value the program sees, with escapes decoded. */
  value: string;
}

/**
 * `incompleteFiles` lists every requested file that was not fully read, with
 * `partial: true`. Their values may be missing from `literals`.
 */
export interface StringLiteralsResult extends QueryDiagnostics {
  literals: StringLiteral[];
}

/** Return the static string values in the given TS/JS files asynchronously. */
export function stringLiterals(
  options: WithInvocationOptions<StringLiteralsOptions>,
): Promise<WithInvocationResult<StringLiteralsResult>>;
