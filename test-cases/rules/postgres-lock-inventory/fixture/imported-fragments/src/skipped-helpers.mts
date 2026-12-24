import sql, { type SQLStatement } from "sql-template-strings";
import { log } from "@example/log";
import { addLock, checkKind, relayLockWhole } from "./statement-helpers.mts";

export interface Options {
  kind: string;
  label: string;
}

// These helpers take plain parameters, so main reads them too. The call to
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

// These calls cannot reach the statement, or cannot change it.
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
