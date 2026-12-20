const LEAF = ["example"] as const;
(LEAF as readonly string[]).at(0);
(LEAF!).slice(0);
((LEAF)).includes("example");
(LEAF satisfies readonly string[]).join(",");
export const EXPLAIN_SCENARIO_IDS = [...LEAF];
