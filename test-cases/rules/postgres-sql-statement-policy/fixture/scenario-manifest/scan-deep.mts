const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.slice().forEach((r, i, a) => { a[0].name = "other"; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
