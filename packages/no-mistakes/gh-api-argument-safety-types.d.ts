import type { Unanalyzable } from "./traversal-types";

/** A module and export treated as a `gh` or `gh api` argument-array wrapper. */
export interface GhApiWrapperTarget {
  /** Import specifier or repository module exporting the wrapper. */
  module: string;
  /** Exported function name (or member path). */
  export: string;
  /** Optional one-based position of the argument array (`1..=32`). When omitted alongside `programPosition`, defaults to `2` (exec-style). */
  argumentPosition?: number;
  /** Optional one-based position of the executable name (`1..=32`). When omitted alongside `argumentPosition`, defaults to `1`. */
  programPosition?: number;
  /** Whether the first element of the argument array must be `"api"` (default `true`). */
  includesApi?: boolean;
}

/** Options for the `gh-api-argument-safety` check rule. */
export interface GhApiArgumentSafetyOptions {
  /** Additional module/export wrappers treated as `gh` or `gh api` launchers. */
  wrappers?: GhApiWrapperTarget[];
  /** Optional repo-relative globs selecting standalone shell scripts (defaults to shell extensions in scope). */
  shellFiles?: string[];
  /** Optional override for endpoint query-string findings. */
  endpointMessage?: string;
  /** Optional override for missing-method findings. */
  methodMessage?: string;
  /** Optional override for unquoted shell metacharacter findings. */
  shellQuotingMessage?: string;
  /** Policy for unanalyzable calls, arrays, paths, or shell syntax (default: `"report"`). */
  unanalyzable?: Unanalyzable;
}
