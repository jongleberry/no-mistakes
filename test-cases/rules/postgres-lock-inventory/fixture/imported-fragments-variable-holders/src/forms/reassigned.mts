import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A reassigned variable that can hold either of two fragments.
export async function reassignedFilter() {
  let filter = ACTIVE_LOCKED;
  if (on) {
    filter = SECOND_LOCKED;
  }
  await query(filtered({ filter }));  // LOCK
  let plain = PLAIN_TAIL;
  if (on) {
    plain = PLAIN_TAIL;
  }
  await query(filtered({ filter: plain }));
}

// A reassignment inside a loop keeps the prior cautious read: a later
// iteration can observe effects the bounded either/or proof does not model.
export async function reassignedFilterInLoop() {
  let filter = ACTIVE_LOCKED;
  while (on) {
    filter = SECOND_LOCKED;
    break;
  }
  await query(filtered({ filter })); // GAP
}
