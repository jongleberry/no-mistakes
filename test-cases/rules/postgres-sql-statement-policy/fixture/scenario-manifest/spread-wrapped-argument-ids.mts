const LEAF = ["example", "removed"];
function receive(value: readonly string[]) {}
receive(LEAF as readonly string[]);
export const EXPLAIN_SCENARIO_IDS = [...LEAF];
