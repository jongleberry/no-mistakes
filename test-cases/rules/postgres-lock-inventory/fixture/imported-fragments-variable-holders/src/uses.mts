import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { filtered } from "./helpers.mts";

// A fragment held in an object or array variable reaches the helper exactly
// as one written inline does; a spread may replace it, so that call can only
// be reported unresolved. Locks are reported where the fragment is written.
export async function holders(options: { filter: SQLStatement }) {
  const settings = { filter: sql`active FOR UPDATE` }; // LOCK
  const replaceable = { filter: sql`second FOR UPDATE`, ...options };
  const filter = sql`third FOR UPDATE`; // LOCK
  const list = [sql`listed FOR UPDATE`];
  await query(filtered(settings));
  await query(filtered(replaceable)); // GAP
  await query(filtered({ filter }));
  await query(filtered({ filter: sql`fourth FOR UPDATE` })); // LOCK
  await query(filtered({ filter: list[0] })); // GAP
}

// A fragment that arrives through a spread element of an array variable is
// just as unknown as one written as an element: the use is unresolved.
export async function spreadArrays(on: boolean) {
  const parts = [...(on ? [sql`spread FOR UPDATE`] : [])];
  await query(filtered({ filter: parts[0] })); // GAP
}
