const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const row = [...ROWS, { name: "second" }][0]; row.name = "other";
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
