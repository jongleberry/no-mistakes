import type { ComplexityBaselineEntry } from "./complexity-types";
import type { Unanalyzable } from "./traversal-types";

export type LcovProvider = "bun" | "vitest-v8";
export type LcovProviders = Record<string, LcovProvider>;
export type LcovProviderMode = "preserve-hits" | "executable-lines";

export type CoveragePatchAggregate = "diff" | "file";

/** Options for the coverage-patch rule used by check() and analyzeProject(). */
export interface CoveragePatchRuleOptions {
  unanalyzable?: Unanalyzable;
  /** Git revision whose merge base with head (or HEAD when omitted) defines the patch. */
  base: string;
  /** Optional Git revision whose tree is compared against the merge base instead of the current worktree. */
  head?: string;
  /** Ignore changes in trailing whitespace at end of line (equivalent to git diff --ignore-space-at-eol). Defaults to false. */
  ignoreWhitespaceEol?: boolean;
  /** Repository-relative LCOV report paths or globs, or absolute literal paths inside the repository, merged before testing changed lines. */
  lcovFiles: string[];
  /** Repository-relative report globs mapped to the tool that wrote each report. */
  lcovProviders?: LcovProviders;
  /** How Bun LCOV reconciliation handles specifier re-exports (`preserve-hits` by default). */
  lcovProviderMode?: LcovProviderMode;
  /** Fail the entry when its reports together hold no SF: record, even if the diff changes none of its files. Defaults to false. */
  requireRecords?: boolean;
  /** Pool instrumented changed lines per rule entry (default) or require each file to pass. */
  aggregate?: CoveragePatchAggregate;
  /** Minimum covered percentage of instrumented changed lines (0–100). */
  min: number;
  baselineFile?: string;
  /** Each uncovered-lines entry caps the number of missed lines for its file. */
  exceptions?: ComplexityBaselineEntry[];
  /** Path prefixes stripped from LCOV SF records (absolute prefixes, or relative subpaths stripped after root / CI work stripping). */
  stripPrefixes?: string[];
}
