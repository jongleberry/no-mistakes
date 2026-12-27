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
  await query(filtered({ filter }));  // GAP
  let plain = PLAIN_TAIL;
  if (on) {
    plain = PLAIN_TAIL;
  }
  await query(filtered({ filter: plain }));
}
