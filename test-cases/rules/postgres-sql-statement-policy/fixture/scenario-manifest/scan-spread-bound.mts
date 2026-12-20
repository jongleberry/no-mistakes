const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const [first] = [...ROWS]; first.name = "other";
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
