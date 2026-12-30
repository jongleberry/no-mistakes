import type { LcovProviders } from "./coverage-patch-types";
import type { ComplexityFolderThreshold, ComplexityRuleOptions } from "./complexity-types";

/** Select which functions the CRAP rule scores. */
export type CrapScope =
  | { kind: "project" }
  | { kind: "file"; paths: string[] }
  | { kind: "diff"; base: string };

/**
 * How a function with no usable LCOV line coverage is scored. `unanalyzable`
 * follows the rule's unanalyzable policy; `complexity` scores it as fully
 * covered, so its CRAP score equals its complexity. This applies only to a
 * function with no LCOV record; malformed or unreadable reports still follow
 * the unanalyzable policy.
 */
export type CrapUnknownCoverage = "unanalyzable" | "complexity";

/** CRAP inherits includeGenerated from ComplexityRuleOptions (default: false). */
export interface CrapRuleOptions extends Omit<
  ComplexityRuleOptions,
  "max" | "fileMax" | "thresholds"
> {
  /** Folder overrides for the per-function score ceiling. */
  thresholds?: ComplexityFolderThreshold[];
  /** Default score ceiling (30). */
  max?: number;
  /** Repository-relative paths to LCOV, Go cover profiles or coverage.py JSON reports. */
  lcovFiles?: string[];
  /** Repository-relative report globs mapped to the tool that wrote each report. */
  lcovProviders?: LcovProviders;
  /** Functions to score (defaults to project scope). */
  scope?: CrapScope;
  /** Scoring for functions with unknown coverage (defaults to `unanalyzable`). */
  unknownCoverage?: CrapUnknownCoverage;
}
