const ROWS = [{ name: "example", meta: { x: 0 } }] as const;
ROWS.forEach(({ name }) => console.log(name));
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
