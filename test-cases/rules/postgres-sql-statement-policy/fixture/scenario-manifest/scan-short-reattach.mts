const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.forEach((row, i, rows) => { rows = rows.slice(); ({ rows } = { rows: ROWS }); rows[0] = other; });
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
