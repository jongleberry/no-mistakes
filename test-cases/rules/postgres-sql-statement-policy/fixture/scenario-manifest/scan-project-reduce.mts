const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
ROWS.map(row => ({ name: row })).reduce((acc, w) => { acc.name = "other"; return w.name; }, {});
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
