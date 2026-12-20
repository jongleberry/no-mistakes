const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.reduce((acc, row) => { acc.name = "other"; return flag ? acc : row; }, {});
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
