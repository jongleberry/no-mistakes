import { writeCheckBaseline } from "no-mistakes";
import type {
  BatchedCheckOptions,
  CheckOptions,
  CheckReport,
  CheckRuleGroup,
  CheckRuleRequirement,
  CheckRuleSelector,
  SkippedRule,
  SkippedRuleReason,
  WriteCheckBaselineOptions,
} from "no-mistakes";

export const group: CheckRuleGroup = "postgres";
export const requirement: CheckRuleRequirement = "schemaCatalogPath";
export const selectors: CheckRuleSelector[] = [
  `group:${group}`,
  `requires:${requirement}`,
  "postgres-object-naming",
];
export const partialOptions: CheckOptions = { files: ["changed.test.ts"] };
export const partial = (report: CheckReport): true | undefined => report.partial;
export const fullOnly: SkippedRuleReason = "requires-full-check";
export const options: CheckOptions = {
  only: ["requires:schemaCatalogPath"],
  skip: ["group:postgres", "postgres-object-naming"],
};
export const batched: BatchedCheckOptions = {
  only: selectors,
  skip: ["group:github-actions"],
};
export const reason: SkippedRuleReason = "matched-skip";
export const skipped: SkippedRule = {
  rule: "postgres-object-naming",
  reason,
  selector: "group:postgres",
};
export const checkSkipped = (report: CheckReport): SkippedRule[] | undefined => report.skippedRules;
export const writeBaseline = (input: WriteCheckBaselineOptions) => writeCheckBaseline(input);
