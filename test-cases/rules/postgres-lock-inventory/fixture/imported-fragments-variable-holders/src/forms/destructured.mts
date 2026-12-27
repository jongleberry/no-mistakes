import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A destructured property of a fragment-holding object.
export async function destructuredFilter() {
  const options = { filter: ACTIVE_LOCKED };
  const { filter } = options;
  await query(filtered({ filter }));  // LOCK
  const plainOptions = { filter: PLAIN_TAIL };
  const { filter: plainFilter } = plainOptions;
  await query(filtered({ filter: plainFilter }));
}
