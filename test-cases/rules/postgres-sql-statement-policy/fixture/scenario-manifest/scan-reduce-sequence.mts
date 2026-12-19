const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
ROWS.reduce((acc, row) => (acc.name = "other", row), {});
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
