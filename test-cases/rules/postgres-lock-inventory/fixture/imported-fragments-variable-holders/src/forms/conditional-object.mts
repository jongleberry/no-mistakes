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
  await query(filtered(options));  // LOCK
  const plain = on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL };
  await query(filtered(plain));
}

// A copied conditional object is the same proven choice at the call.
export async function copiedConditionalObject() {
  const options = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  const copied = options;
  await query(filtered(copied)); // LOCK
}
