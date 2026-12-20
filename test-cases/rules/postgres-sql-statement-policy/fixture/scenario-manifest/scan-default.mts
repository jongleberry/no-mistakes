const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
({ x: ROWS[0].name = "other" } = source);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
