const LEAF = ["example"] as const;
const count = (LEAF as readonly string[]).length;
function receive(value: readonly string[]) {
  const LEAF = [...value];
  (LEAF as string[]).length = 0;
  return LEAF.length + count;
}
export const EXPLAIN_SCENARIO_IDS = [...LEAF];
