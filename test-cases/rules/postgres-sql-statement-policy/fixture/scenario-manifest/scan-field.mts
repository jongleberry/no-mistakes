const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const first = ROWS[0].name; publish(first);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
