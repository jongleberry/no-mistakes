import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import * as fragments from "./fragments.mts";
import { arrow, defaulted, emptyOptions, every, exits, filtered, limited, namedType, note, optional, pair, positional, renamed, repeated, unreachable, whole } from "./fragments.mts";

export async function direct(ownerId: string, id: string, lock: boolean) {
  await query(namedType({ ownerId, subjectId: sql`${id} FOR UPDATE` })); // LOCK
  await query(namedType({ ownerId, subjectId: sql`${id}` })); // CLEAN
  await query(renamed({ ownerId, "subjectId": sql`${id} FOR UPDATE` })); // LOCK
  await query(renamed({ ownerId, "subjectId": sql`${id}` })); // CLEAN
  await query(arrow({ ownerId, subjectId: sql`${id} FOR UPDATE` })); // LOCK
  await query(arrow({ ownerId, subjectId: sql`${id}` })); // CLEAN
  await query(defaulted({ ownerId })); // LOCK
  await query(defaulted({ ownerId, tail: sql` LIMIT 1` })); // CLEAN
  await query(emptyOptions()); // LOCK
  await query(emptyOptions({ tail: sql`` })); // CLEAN
  await query(optional({ ownerId, tail: sql` FOR UPDATE` })); // LOCK
  await query(optional({ ownerId })); // CLEAN
  await query(repeated({ lock: true })); // LOCK
  await query(repeated({ lock: false })); // CLEAN
  await query(repeated({ lock })); // LOCK
  await query(whole({ ownerId, subjectId: sql`${id} FOR UPDATE` })); // LOCK
  await query(whole({ ownerId, subjectId: sql`${id}` })); // CLEAN
  await query(positional(ownerId, sql`${id} FOR UPDATE`)); // LOCK
  await query(positional(ownerId, sql`${id}`)); // CLEAN
  await query(pair(sql`${ownerId}`, sql`${id} FOR UPDATE`)); // LOCK
  await query(pair(sql`${ownerId}`, sql`${id}`)); // CLEAN
  await query(every([sql`a = ${id}`, sql`b = ${id} FOR UPDATE`])); // LOCK
  await query(every([sql`a = ${id}`, sql`b = ${id}`])); // CLEAN
  await query(limited(sql`SELECT id FROM t WHERE id = ${id}`, 5)); // CLEAN
  await query(exits({ ownerId, tail: sql` FOR UPDATE` })); // LOCK
  await query(exits({ ownerId })); // CLEAN
  await query(unreachable({ tail: sql` LIMIT 1` })); // CLEAN
  await query(namedType({ ownerId, subjectId: (sql`${id} FOR UPDATE` as SQLStatement)! })); // LOCK
  await query(positional(ownerId, sql`${id}` as SQLStatement)); // CLEAN
  const subjectId = sql`${id} FOR UPDATE`; // LOCK
  await query(namedType({ ownerId, subjectId }));
  for (const each of [ownerId, id]) {
    await query(namedType({ ownerId: each, subjectId: sql`${id} FOR UPDATE` })); // LOCK
  }
}

export async function statementCall(id: string) {
  const locked = sql`SELECT id FROM t WHERE id = ${id}`;
  filtered(locked, { tail: sql` FOR UPDATE` }); // LOCK
  await query(locked);
  const plain = sql`SELECT id FROM t WHERE id = ${id}`;
  filtered(plain, { tail: sql` LIMIT 1` });
  await query(plain); // CLEAN
}

declare function report(details: { label: string }): void;

// The same arguments, built by a helper of this file. A lock is reported on
// the line that writes it.
function composed(ownerId: string, id: string, lock: boolean) {
  const subjectId = lock ? sql`${id} FOR UPDATE` : sql`${id}`; // LOCK
  return sql`SELECT 1 WHERE EXISTS (`.append(namedType({ ownerId, subjectId })).append(sql`)`);
}
function composedPositional(ownerId: string, id: string) {
  const subjectId = sql`${id} FOR UPDATE`; // LOCK
  return sql`SELECT 1 WHERE EXISTS (`.append(positional(ownerId, subjectId)).append(sql`)`);
}
function forwarded({ ownerId, subjectId }: fragments.GrantArgs) {
  return namedType({ ownerId, subjectId });
}
function spread(options: { ownerId: string }, id: string) {
  return whole({ ...options, subjectId: sql`${id} FOR UPDATE` }); // LOCK
}
function noted(options: { label: string }, id: string) {
  note(options);
  const statement = sql`SELECT id FROM t FOR UPDATE`;
  report({ ...options, statement });
  return limited(sql`SELECT id FROM t WHERE id = ${id}`, 5);
}

export async function indirect(ownerId: string, id: string, options: { ownerId: string; label: string }) {
  await query(composed(ownerId, id, true));
  await query(composed(ownerId, id, false)); // CLEAN
  await query(composedPositional(ownerId, id));
  await query(forwarded({ ownerId, subjectId: sql`${id} FOR UPDATE` })); // LOCK
  await query(forwarded({ ownerId, subjectId: sql`${id}` })); // CLEAN
  await query(spread(options, id));
  await query(noted(options, id)); // CLEAN
}
