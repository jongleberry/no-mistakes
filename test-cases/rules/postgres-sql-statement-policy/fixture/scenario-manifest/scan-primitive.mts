const ids = ["example"]; const copy = ids.map(id => ({ id })); copy[0].id = "other";
export const EXPLAIN_SCENARIO_IDS = [...ids];
