const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const alias = ROWS; alias.push(other);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
