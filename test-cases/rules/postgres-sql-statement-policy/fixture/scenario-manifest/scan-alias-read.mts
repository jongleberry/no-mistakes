const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const alias = ROWS; const row = alias[0]; const name = row.name;
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
