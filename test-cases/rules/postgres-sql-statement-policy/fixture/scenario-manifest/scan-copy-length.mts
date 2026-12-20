const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
const copy = ROWS.slice(); publish(copy.length);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
