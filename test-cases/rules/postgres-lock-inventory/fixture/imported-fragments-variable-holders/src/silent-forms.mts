import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "./helpers.mts";
import { nsActiveRows, nsPlainRows } from "./ns-helpers.mts";
import {
  ACTIVE_LOCKED,
  PLAIN_TAIL,
  SECOND_LOCKED,
} from "./spread-fragments.mts";

declare const on: boolean;

function here({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

// A fragment of another module that a namespace member names in a helper's
// own template: the helper reads the lock, its plain twin stays clean.
export async function namespaceMembers() {
  await query(nsActiveRows());
  await query(nsPlainRows());
}

// A fragment inside an object given to a helper of another file, inline or
// through a variable.
export async function objectArguments() {
  await query(filtered({ filter: ACTIVE_LOCKED }));
  await query(filtered({ filter: PLAIN_TAIL }));
  const options = { filter: ACTIVE_LOCKED };
  await query(filtered(options));
  const plainOptions = { filter: PLAIN_TAIL };
  await query(filtered(plainOptions));
}

// A reassigned variable that can hold either of two fragments.
export async function reassignedFilter() {
  let filter = ACTIVE_LOCKED;
  if (on) {
    filter = SECOND_LOCKED;
  }
  await query(filtered({ filter }));
  let plain = PLAIN_TAIL;
  if (on) {
    plain = PLAIN_TAIL;
  }
  await query(filtered({ filter: plain }));
}

// A conditional value inside the object.
export async function conditionalValue() {
  const options = { filter: on ? ACTIVE_LOCKED : SECOND_LOCKED };
  await query(filtered(options));
  const plainOptions = { filter: on ? PLAIN_TAIL : PLAIN_TAIL };
  await query(filtered(plainOptions));
}

// A conditional that picks between two objects.
export async function conditionalObject() {
  const options = on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED };
  await query(filtered(options));
  const plain = on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL };
  await query(filtered(plain));
}

// A destructured property of a fragment-holding object.
export async function destructuredFilter() {
  const options = { filter: ACTIVE_LOCKED };
  const { filter } = options;
  await query(filtered({ filter }));
  const plainOptions = { filter: PLAIN_TAIL };
  const { filter: plainFilter } = plainOptions;
  await query(filtered({ filter: plainFilter }));
}

// A copy of a fragment-holding object.
export async function copiedOptions() {
  const options = { filter: ACTIVE_LOCKED };
  const copy = options;
  await query(filtered(copy));
  const plainOptions = { filter: PLAIN_TAIL };
  const plainCopy = plainOptions;
  await query(filtered(plainCopy));
}

// The same-module forms of #9064's comment: a conditional object or a spread
// argument at the helper's call, and a call beside a spread in the object.
export async function sameFileForms(...args: { filter: SQLStatement }[]) {
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED }));
  await query(here(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(here(...args));
  const options = { filter: PLAIN_TAIL };
  await query(here({ filter: ACTIVE_LOCKED, ...options }));
}
