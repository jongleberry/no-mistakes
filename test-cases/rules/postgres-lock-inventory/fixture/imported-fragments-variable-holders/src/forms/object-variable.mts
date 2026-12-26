import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A fragment inside an object given to a helper through a variable.
export async function objectVariable() {
  const options = { filter: ACTIVE_LOCKED };
  await query(filtered(options));  // LOCK
  const plainOptions = { filter: PLAIN_TAIL };
  await query(filtered(plainOptions));
}
