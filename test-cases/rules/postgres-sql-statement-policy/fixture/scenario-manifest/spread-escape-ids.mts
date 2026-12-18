const ids = ["example"];

function trim(ids: string[]) {
  ids.pop();
}

trim(ids);

export const EXPLAIN_SCENARIO_IDS = [...ids];
