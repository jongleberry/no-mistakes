const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.forEach(({ meta }) => { meta.x = 1; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
