import type {
  ComplexityFolderThreshold,
  ComplexityRuleOptions,
  CrapRuleOptions,
} from "no-mistakes";

export function functionLimit(threshold: ComplexityFolderThreshold): number {
  return threshold.max;
}

const thresholds: ComplexityFolderThreshold[] = [{ paths: ["src/**"], max: 8 }];
export const crap: CrapRuleOptions = { thresholds };
export const complexity: ComplexityRuleOptions = {
  thresholds: [
    ...thresholds,
    { paths: ["parser/**"], max: 10, fileMax: 50 },
    { paths: ["legacy/**"], fileMax: 75 },
  ],
};
