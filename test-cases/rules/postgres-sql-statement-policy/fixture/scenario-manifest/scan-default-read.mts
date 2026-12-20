const ROWS = [{ name: "example", count: 1, meta: { x: 0 } }, { name: "second", count: 2, meta: { x: 1 } }] as const;
let row, keyed, label, local, copy;
[row = ROWS[0]] = []; ({ keyed = ROWS[0] } = {}); [label = ROWS[0].name] = []; [local = { name: "local" }] = []; [[...copy] = ROWS] = [];
local.name = "changed"; copy[0] = { name: "local" }; publish(row.name, keyed.name, label);
export const EXPLAIN_SCENARIO_IDS = ROWS.map(row => row.name);
