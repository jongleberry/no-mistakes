const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const r = ROWS.slice().find(Boolean)!; r.name = "changed";
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
