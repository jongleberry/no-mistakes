import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import * as fragments from "./fragments.mts";
import { computed, defaulted, extends_, isOpen, many, namedType, nested, positional, rest, returnsIt, tuple } from "./fragments.mts";
import { missing } from "./missing.mts";

declare function made(): SQLStatement;
declare const either: typeof namedType;

export async function origins(ownerId: string, options: fragments.GrantArgs, given: SQLStatement) {
  await query(namedType(options)); // GAP
  await query(namedType({ ownerId, subjectId: given })); // GAP
  await query(namedType({ ownerId, subjectId: made() })); // GAP
  await query(namedType({ ownerId, subjectId: sql`a`.append(given) })); // GAP
  await query(namedType({ ...options, subjectId: sql`a` })); // GAP
  await query(defaulted({ ownerId, tail: given })); // GAP
  await query(positional(ownerId, given)); // GAP
  await query(either({ ownerId, subjectId: sql`a` })); // GAP
  await query(missing({ ownerId, subjectId: sql`a` })); // GAP
  await query(fragments.namedType({ ownerId, subjectId: sql`a` })); // GAP
}

export async function patterns(ownerId: string, a: boolean, b: boolean, c: boolean, d: boolean, e: boolean) {
  await query(rest({ ownerId, subjectId: sql`a` })); // GAP
  await query(nested({ by: { subjectId: sql`a` } })); // GAP
  await query(tuple([sql`a`, sql`b`])); // GAP
  await query(computed({ ownerId, subjectId: sql`a` })); // GAP
  await query(many({ a, b, c, d, e, tail: sql` LIMIT 1` })); // GAP
}

export async function writes(ownerId: string) {
  await query(extends_({ tail: sql`SELECT 1` })); // GAP
  await query(returnsIt({ tail: sql`SELECT 1` })); // GAP
  const shared = sql`SELECT 1`;
  extends_({ tail: shared });
  await query(shared); // GAP
  const subject = sql`a`;
  const copied = positional(ownerId, subject);
  subject.append(sql` FOR UPDATE`);
  await query(copied); // GAP
}

declare function changes(statement: SQLStatement): void;
const shared = sql`a`;
export async function moduleLevel(ownerId: string) {
  await query(namedType({ ownerId, subjectId: shared })); // GAP
}

export async function changed(ownerId: string, lock: boolean) {
  const conditional = sql`a`;
  if (lock) conditional.append(sql` FOR UPDATE`);
  await query(namedType({ ownerId, subjectId: conditional })); // GAP
  const passed = sql`a`;
  changes(passed);
  await query(namedType({ ownerId, subjectId: passed })); // GAP
  const looped = sql`a`;
  for (let index = 0; index < 2; index++) {
    await query(namedType({ ownerId, subjectId: looped })); // GAP
    looped.append(sql` FOR UPDATE`);
  }
  const closed = sql`a`;
  const change = () => closed.append(sql` FOR UPDATE`);
  change();
  await query(namedType({ ownerId, subjectId: closed })); // GAP
  const deferred = sql`a`;
  const later = () => query(namedType({ ownerId, subjectId: deferred })); // GAP
  deferred.append(sql` FOR UPDATE`);
  await later();
  let replaced = sql`a`;
  replaced = made();
  await query(namedType({ ownerId, subjectId: replaced })); // GAP
}

// The callee's result is a boolean, which must not read as `undefined`.
function gated(status: string) {
  const statement = sql`SELECT id FROM t`;
  if (isOpen({ status })) statement.append(sql` FOR UPDATE`);
  return statement;
}
export async function scalar(status: string) {
  await query(gated(status)); // GAP
}
