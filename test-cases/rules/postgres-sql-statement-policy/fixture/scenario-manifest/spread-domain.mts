import { MID_IDS } from "./spread-mid.mts";

const LOCAL_IDS = ["local-a"] as const;

export const EXPLAIN_SCENARIO_IDS: readonly string[] = [
  ...MID_IDS,
  "domain-a",
  ...LOCAL_IDS,
];
