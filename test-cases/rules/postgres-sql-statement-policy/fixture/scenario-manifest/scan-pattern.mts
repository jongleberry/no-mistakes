const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
[ROWS[0]] = pair;
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
