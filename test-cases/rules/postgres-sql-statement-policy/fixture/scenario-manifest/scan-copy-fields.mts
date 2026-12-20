const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
const a = ROWS.toSorted(); const b = a.toReversed(); publish(a.length, b.length, b[0].name);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
