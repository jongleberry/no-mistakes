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
  await query(nsActiveRows()); // LOCK
  await query(nsPlainRows());
}

// The same-module forms of #9064's comment. The inline conditional object
// reads its lock when every arm settles, the plain twin stays quiet, and the
// forms the walk cannot settle are unanalyzable rather than silent.
export async function sameFileForms(...args: { filter: SQLStatement }[]) {
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // LOCK
  await query(here(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: args[0].filter })); // GAP
  await query(here(...args)); // GAP
  const options = { filter: PLAIN_TAIL };
  await query(here({ filter: ACTIVE_LOCKED, ...options })); // GAP
}


// The #9064 forms against the imported helper: a conditional object or a
// spread argument at the call, and a fragment key beside a spread.
export async function importedHelperForms(...args: { filter: SQLStatement }[]) {
  await query(filtered(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED })); // LOCK
  await query(filtered(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(filtered(...args)); // GAP
  const options = { filter: PLAIN_TAIL };
  await query(filtered({ filter: ACTIVE_LOCKED, ...options })); // GAP
}
