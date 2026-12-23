import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { appended, filtered, named, scoped, spread } from "./fragments.mts";

export async function known(id: string) {
  await query(filtered({ filter: sql`id = ${id} FOR UPDATE` })); // LOCK
  await query(filtered({ filter: sql`id = ${id}` })); // CLEAN
  await query(appended({ filter: sql`id = ${id} FOR UPDATE` })); // LOCK
  await query(appended({ filter: sql`id = ${id}` })); // CLEAN
}

// `ownerId` may be a fragment too, which this tag would write into the text.
export async function unknown(ownerId: string, given: SQLStatement, options: { ownerId: string; filter: SQLStatement }) {
  await query(scoped({ ownerId, filter: sql`active FOR UPDATE` })); // GAP
  await query(named({ ownerId, filter: given })); // GAP
  await query(appended({ filter: given })); // GAP
  await query(spread(options)); // GAP
}
