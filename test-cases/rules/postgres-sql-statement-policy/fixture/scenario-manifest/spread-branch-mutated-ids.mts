const LEAF = ["example", "removed"];
if (process.env.TRIM) {
  for (const id of ["removed"]) {
    LEAF.pop();
  }
}

export const EXPLAIN_SCENARIO_IDS = [...LEAF];
