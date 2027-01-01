import type {
  ComplexityFolderThreshold,
  ComplexityRuleOptions,
  CrapRuleOptions,
} from "no-mistakes";

export function functionLimit(threshold: ComplexityFolderThreshold): number {
  return threshold.max;
}

const combined = { paths: ["parser/**"], max: 10, fileMax: 50 };
const thresholds: ComplexityFolderThreshold[] = [{ paths: ["src/**"], max: 8 }];
export const crap: CrapRuleOptions = { thresholds, includeGenerated: true };
export const complexity: ComplexityRuleOptions = {
  thresholds: [...thresholds, combined, { paths: ["legacy/**"], fileMax: 75 }],
};

// @ts-expect-error CRAP accepts only per-function limits, even through a variable.
export const invalidCrap: CrapRuleOptions = { thresholds: [combined] };
