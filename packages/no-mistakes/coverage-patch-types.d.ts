import type { ComplexityBaselineEntry } from "./complexity-types";

/** Options for the coverage-patch rule used by check() and analyzeProject(). */
export interface CoveragePatchRuleOptions {
  /** Git revision whose merge base with HEAD defines the patch. */
  base: string;
  /** Repository-relative LCOV report paths or globs, merged before testing changed lines. */
  lcovFiles: string[];
  /** Minimum covered percentage of instrumented changed lines per file (0–100). */
  min: number;
  baselineFile?: string;
  /** Each uncovered-lines entry caps the number of missed lines for its file. */
  exceptions?: ComplexityBaselineEntry[];
  /** Path prefixes stripped from LCOV SF records (absolute prefixes, or relative subpaths stripped after root / CI work stripping). */
  stripPrefixes?: string[];
}
