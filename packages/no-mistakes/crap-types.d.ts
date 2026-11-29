import type { ComplexityRuleOptions } from "./complexity-types";

/** Select which functions the CRAP rule scores. */
export type CrapScope =
  | { kind: "project" }
  | { kind: "file"; paths: string[] }
  | { kind: "diff"; base: string };

/** Options for the opt-in CRAP check rule. */
export interface CrapRuleOptions extends Omit<ComplexityRuleOptions, "max"> {
  /** Default score ceiling (30). */
  max?: number;
  /** Repository-relative LCOV report paths. */
  lcovFiles?: string[];
  /** Functions to score (defaults to project scope). */
  scope?: CrapScope;
}
