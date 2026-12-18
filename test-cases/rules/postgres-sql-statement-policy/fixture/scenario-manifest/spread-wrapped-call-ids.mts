const LEAF = ["example", "removed"];
(LEAF as string[]).pop();
(LEAF!).pop();
((LEAF)).pop();
(LEAF satisfies string[]).pop();
export const EXPLAIN_SCENARIO_IDS = [...LEAF];
