import sql, { type SQLStatement } from "sql-template-strings";
import { log } from "@example/log";
import { addLock, checkKind, relayLockWhole } from "./statement-helpers.mts";

export interface Options {
  kind: string;
  label: string;
}

// These helpers take plain parameters. The call to
// `addLock` cannot be run, and the object it is given holds the statement.
export function spreadFirst(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  addLock({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function spreadLast(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  addLock({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function relayedFirst(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  relayLockWhole({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function relayedLast(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  relayLockWhole({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function spreadTwice(id: string, options: Options, others: Options) {
  const tail = sql` LIMIT 1`;
  const details = { ...options, tail };
  addLock({ ...details, ...others });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function insideObject(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  log({ parts: [tail], ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function lockGiven(statement: SQLStatement, options: Options) {
  addLock({ ...options, tail: statement });
}
export function relayGiven(statement: SQLStatement, options: Options) {
  relayLockWhole({ ...options, tail: statement });
}
// Each result holds the statement that the helper was given.
function same(details: Options & { tail: SQLStatement }) {
  const fallback = sql` LIMIT 2`;
  return details.kind ? details : { tail: fallback };
}
function copied(details: object) {
  const first = sql` ORDER BY id`;
  return { first, ...details };
}
function listed(tail: SQLStatement) {
  const first = sql` ORDER BY id`;
  return [first, tail];
}
function labelled(tail: SQLStatement) {
  const text = sql`label`;
  return { text, tail };
}
export function returnedSame(options: Options) {
  const tail = sql` LIMIT 1`;
  addLock(same({ ...options, tail }));
  return sql`SELECT id FROM t`.append(tail);
}
export function returnedCopy(options: Options) {
  const tail = sql` LIMIT 1`;
  addLock(copied({ ...options, tail }));
  return sql`SELECT id FROM t`.append(tail);
}
export function returnedList() {
  const tail = sql` LIMIT 1`;
  addLock(listed(tail));
  return sql`SELECT id FROM t`.append(tail);
}
export function returnedBesideText() {
  const tail = sql` LIMIT 1`;
  addLock(labelled(tail));
  return sql`SELECT id FROM t`.append(tail);
}
export function mergedSpreads(options: Options, others: Options) {
  const tail = sql` LIMIT 1`;
  const first = { paging: { tail }, ...options };
  const second = { sorting: { other: sql`x` }, ...others };
  const merged = { ...first.paging, ...second.sorting };
  log(merged.tail);
  return sql`SELECT id FROM t`.append(tail);
}
export function overwritten(options: Options) {
  const tail = sql` LIMIT 1`;
  const first = { paging: { tail }, ...options };
  const merged = { tail: null, ...first.paging };
  log(merged.tail);
  return sql`SELECT id FROM t`.append(tail);
}

// These calls cannot reach the statement, or cannot change it.
export function returnedUnused(options: Options) {
  const tail = sql` FOR UPDATE`;
  log(options);
  same({ ...options, tail });
  const copy = copied({ ...options, tail });
  return copy ? sql`SELECT id FROM t`.append(tail) : sql`SELECT id FROM u`.append(tail);
}
export function writtenLast(options: Options) {
  const tail = sql` FOR UPDATE`;
  const first = { paging: { tail }, ...options };
  const merged = { ...first.paging, tail: null };
  log(merged.tail);
  return sql`SELECT id FROM t`.append(tail);
}
export function unusedLock(id: string, options: Options) {
  const other = sql`SELECT id FROM u`;
  log({ ...options, other });
  log({ other, ...options });
  relayLockWhole({ ...options, tail: other });
  lockGiven(other, options);
  return sql`SELECT id FROM t WHERE id = ${id} FOR UPDATE`;
}
export function logged(id: string, options: Options) {
  const tail = sql` LIMIT 1`;
  log({ ...options, id });
  log({ id, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function loggedLock(id: string, options: Options) {
  const tail = sql` FOR UPDATE`;
  log({ ...options, id });
  log({ id, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
export function checkedLock(id: string, options: Options) {
  const tail = sql` FOR UPDATE`;
  log(options);
  checkKind({ ...options, tail });
  checkKind({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function order(options: Options & { extra?: SQLStatement }) {
  return options.kind ? sql` ORDER BY kind` : sql` ORDER BY id`;
}
export function orderedLock(options: Options) {
  log(options);
  return sql`SELECT id FROM t`.append(order({ extra: sql`x`, ...options })).append(sql` FOR UPDATE`);
}
