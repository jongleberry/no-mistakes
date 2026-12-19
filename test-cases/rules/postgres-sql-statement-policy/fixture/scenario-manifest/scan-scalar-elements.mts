const values = ["example"];
const value = values[0];
publish(value, values[0]);
values.forEach(item => publish(item));
export const EXPLAIN_SCENARIO_IDS = [...values];
