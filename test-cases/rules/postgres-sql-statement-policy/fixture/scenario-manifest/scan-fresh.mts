const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const copy = ROWS.map(row => ({ name: row.name })); copy[0]!.name = "other";
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
