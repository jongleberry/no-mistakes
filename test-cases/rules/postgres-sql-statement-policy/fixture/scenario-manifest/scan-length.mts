const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
publish(ROWS.length);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
