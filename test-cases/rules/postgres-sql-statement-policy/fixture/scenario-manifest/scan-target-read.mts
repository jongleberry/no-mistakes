const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
const local = {}; [local.row] = ROWS; let row, name, size, rest; [row, { name = "" }] = ROWS; ({ length: size, ...rest } = ROWS); rest[0] = {}; publish(row.name, name, size);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
