/** Why a configured rule was skipped by check selectors. */
export type SkippedRuleReason =
  | "matched-skip"
  | "excluded-by-only"
  | "requires-full-check"
  | "outside-file-selection";

/** A configured rule skipped by rule or file selection. */
export interface SkippedRule {
  /** Canonical rule ID of the skipped rule. */
  rule: string;
  /** Reason for omitting this rule or application. */
  reason: SkippedRuleReason;
  /** Rule selector or explanation of the file restriction. */
  selector: string;
  /** One-based position among applications of this rule, when reported individually. */
  applicationIndex?: number;
}
