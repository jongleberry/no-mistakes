import type { SQLStatement } from "sql-template-strings";
import SQL from "sql-template-strings";
import { query, sql } from "@example/db";

// The same shapes through a helper of the query's own file, and through the
// sql-template-strings twin, which binds every value: no fragment it is given
// can reach the text, so its queries stay clean.
function here({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
function twinHere({ filter }: { filter: SQLStatement }) {
  return SQL`SELECT id FROM members WHERE ${filter}`;
}
export async function sameFile(options: { filter: SQLStatement }) {
  const settings = { filter: sql`active FOR UPDATE` }; // LOCK
  const replaceable = { filter: sql`second FOR UPDATE`, ...options };
  await query(here(settings));
  await query(here(replaceable)); // GAP
  await query(twinHere(settings));
  await query(twinHere(replaceable));
}
