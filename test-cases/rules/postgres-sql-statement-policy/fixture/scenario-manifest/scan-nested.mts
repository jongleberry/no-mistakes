const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const copy = ROWS.map(row => ({ meta: row.meta })); copy[0].meta.x++;
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
