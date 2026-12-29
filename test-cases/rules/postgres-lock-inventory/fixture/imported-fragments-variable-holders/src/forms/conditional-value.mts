import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "../helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "../spread-fragments.mts";

declare const on: boolean;

// A conditional value inside the object.
export async function conditionalValue() {
  const options = { filter: on ? ACTIVE_LOCKED : SECOND_LOCKED };
  await query(filtered(options));  // LOCK
  const plainOptions = { filter: on ? PLAIN_TAIL : PLAIN_TAIL };
  await query(filtered(plainOptions));
}

// Destructuring a conditional object keeps the choice of its one property.
export async function destructuredConditionalObject() {
  const options = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  const { filter } = options;
  await query(filtered({ filter })); // LOCK
}
