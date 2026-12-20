const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
const wrapped = ROWS.map(row => ({ name: row, label: row.name })); wrapped.forEach(w => publish(w.name.name, w.label));
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
