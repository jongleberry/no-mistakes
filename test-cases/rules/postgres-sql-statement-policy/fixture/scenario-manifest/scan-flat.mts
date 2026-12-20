const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
const OTHER = [1]; const copy = OTHER.flatMap(() => [...ROWS]); copy[0].name = "other";
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
