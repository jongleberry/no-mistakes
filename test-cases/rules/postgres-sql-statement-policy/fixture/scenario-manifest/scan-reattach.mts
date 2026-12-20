const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.forEach((row, i, a) => { a = []; a = ROWS; a[0] = other; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
