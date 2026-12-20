const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.forEach((r, i, a) => { a = a.slice(i); a[0] = other; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
