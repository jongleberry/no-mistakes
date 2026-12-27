import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A conditional that picks between two objects.
export async function conditionalObject() {
  const options = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  await query(filtered(options));  // GAP
  const plain = on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL };
  await query(filtered(plain));
}
