const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.reduce((acc, row) => { acc.total++; return { total: row.name }; }, {});
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
