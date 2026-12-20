const GROUPS = [["example"], ["second"]];
const copy = GROUPS.at(0)!.slice(); copy.push("other");
export const EXPLAIN_SCENARIO_IDS = GROUPS.flatMap(group => group);
