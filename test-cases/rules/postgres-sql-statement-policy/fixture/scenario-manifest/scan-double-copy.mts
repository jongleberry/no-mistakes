const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
ROWS.forEach((row, i, a) => { a = a.slice(); a = a.slice(); a[0] = other; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
