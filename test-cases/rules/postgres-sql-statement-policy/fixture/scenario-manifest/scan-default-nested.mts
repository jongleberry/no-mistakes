const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
let meta; [{ meta } = ROWS[0]] = []; meta.x = 1;
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
