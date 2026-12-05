import type { ComplexityRuleOptions } from "./complexity-types";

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

/** Options for the opt-in CRAP check rule. */
export interface CrapRuleOptions extends Omit<ComplexityRuleOptions, "max"> {
  /** Default score ceiling (30). */
  max?: number;
  /** Repository-relative LCOV report paths. */
  lcovFiles?: string[];
  /** Functions to score (defaults to project scope). */
  scope?: CrapScope;
  /** Scoring for functions with unknown coverage (defaults to `unanalyzable`). */
  unknownCoverage?: CrapUnknownCoverage;
  /**
   * Repository-relative JSON file in the baseline format (version 1, `file`,
   * `symbol`, `max` entries) whose `max` values are complexity ceilings. A
   * selected function fails when its complexity exceeds its ceiling, whatever
   * its coverage or CRAP budget.
   */
  maxComplexityFile?: string;
}
