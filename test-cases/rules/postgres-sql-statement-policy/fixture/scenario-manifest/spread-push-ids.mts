"use strict";
const LEAF = ["example"];
sync();
console.log("loaded");
LEAF.push("late");

export const EXPLAIN_SCENARIO_IDS = [...LEAF];
