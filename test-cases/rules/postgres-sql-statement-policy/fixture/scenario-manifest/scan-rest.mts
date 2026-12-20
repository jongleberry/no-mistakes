const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
[...ROWS[0].name] = source;
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
