const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
ROWS.reduce((acc, row, i) => { if (i) acc[0].name = "other"; return [...acc, row]; }, []);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
