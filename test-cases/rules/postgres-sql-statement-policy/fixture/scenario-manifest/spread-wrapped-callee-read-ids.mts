const LEAF = ["example"] as const;
(LEAF["at"] as (index: number) => string | undefined)(0);
(LEAF.slice as (start?: number) => string[])(0);
export const EXPLAIN_SCENARIO_IDS = [...LEAF];
