import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A copy of a fragment-holding object.
export async function copiedOptions() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  await query(filtered(copy));  // LOCK
  const plainOptions = { filter: PLAIN_TAIL };
  const plainCopy = plainOptions;
  await query(filtered(plainCopy));
}
