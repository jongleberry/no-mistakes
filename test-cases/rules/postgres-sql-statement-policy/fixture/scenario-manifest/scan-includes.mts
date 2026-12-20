const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
const ok = ROWS.includes(x); console.log(ok);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
