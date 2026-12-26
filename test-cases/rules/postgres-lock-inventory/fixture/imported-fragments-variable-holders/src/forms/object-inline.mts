import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A fragment inside an object given to a helper of another file, written
// inline at the call.
export async function objectInline() {
  await query(filtered({ filter: ACTIVE_LOCKED }));  // LOCK
  await query(filtered({ filter: PLAIN_TAIL }));
}
