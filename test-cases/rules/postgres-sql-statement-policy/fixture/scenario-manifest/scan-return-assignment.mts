const ROWS = [{ name: "example", meta: { x: 0 } }, { name: "second" }] as const;
ROWS.reduce((acc, row) => { acc.name = "other"; return acc = row; }, {});
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
