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
  await query(nsActiveRows()); // GAP
  await query(nsPlainRows());
}

// The same-module forms of #9064's comment. The inline conditional object
// and the spread argument stay silent with a same-file helper: its hole is
// filled in the walk, which never refuses them. The spread-object query does
// not resolve.
export async function sameFileForms(...args: { filter: SQLStatement }[]) {
  await query(here(on ? { filter: ACTIVE_LOCKED } : { filter: SECOND_LOCKED }));
  await query(here(on ? { filter: PLAIN_TAIL } : { filter: PLAIN_TAIL }));
  await query(here(...args));
  const options = { filter: PLAIN_TAIL };
  await query(here({ filter: ACTIVE_LOCKED, ...options })); // GAP
}


// The #9064 forms against the imported helper: a conditional object or a
// spread argument at the call, and a fragment key beside a spread.
export async function importedHelperForms(...args: { tail: SQLStatement }[]) {
  await query(filtered(on ? { tail: ACTIVE_LOCKED } : { tail: SECOND_LOCKED })); // GAP
  // The plain twin over-reports: the settle of a merged conditional object
  // does not reach the imported fragment yet. Unresolved is the safe side.
  await query(filtered(on ? { tail: PLAIN_TAIL } : { tail: PLAIN_TAIL })); // GAP
  await query(filtered(...args)); // GAP
  const options = { tail: PLAIN_TAIL };
  await query(filtered({ tail: ACTIVE_LOCKED, ...options })); // GAP
}
