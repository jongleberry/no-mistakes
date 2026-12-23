import sql, { type SQLStatement } from "sql-template-strings";

export function appended({ id, tail }: { id: string; tail: SQLStatement }) {
  return sql`SELECT ${id}`.append(tail);
}
export function defaulted({ tail = sql` LIMIT 1` }: { tail?: SQLStatement } = {}) {
  return sql`SELECT 1`.append(tail);
}
export function renamed({ "tail": last }) {
  return sql`SELECT 1`.append(last);
}
export function whenGiven({ tail }: { tail?: SQLStatement }) {
  const statement = sql`SELECT 1`;
  if (tail) statement.append(sql` LIMIT 1`);
  return statement;
}
export function appendsTo({ tail }: { tail: SQLStatement }) {
  tail.append(sql` FOR UPDATE`);
  return sql`SELECT 1`;
}
export function returnsIt({ tail }: { tail: SQLStatement }) {
  return tail;
}
export function reads(tail: SQLStatement) {
  return sql`SELECT 1`.append(tail);
}
export function extended(statement: SQLStatement) {
  return statement.append(sql` LIMIT 1`);
}
export function forwards(tail: SQLStatement) {
  return reads(tail);
}
export function lendsItsOwn() {
  const tail = sql` LIMIT 1`;
  return reads(tail);
}
export function lendsInArray() {
  return joined([sql` LIMIT 1`, sql` OFFSET 1`]);
}
function joined(parts: SQLStatement[]) {
  const statement = sql`SELECT 1`;
  for (const part of parts) statement.append(part);
  return statement;
}
export function scalar({ status }: { status: string }) {
  const open = "open";
  sql`SELECT 1`;
  return status === open;
}
function whole(args: { id: string; tail: SQLStatement }) {
  return sql`SELECT ${args.id}`.append(args.tail);
}
export function spreadFirst(options) {
  return whole({ ...options, tail: sql` LIMIT 1` });
}
export function spreadLast(options) {
  return whole({ tail: sql` LIMIT 1`, ...options });
}
function isOpen(status: string) {
  const open = "open";
  return status === open;
}
export function forwardsScalar({ status }: { status: string }) {
  const statement = sql`SELECT 1`;
  if (isOpen(status)) statement.append(sql` FOR UPDATE`);
  return statement;
}
export function assumesScalar(status: string) {
  const statement = sql`SELECT 1`;
  if (isOpen(status)) statement.append(sql` FOR UPDATE`);
  return statement;
}
export function assumesAndLends(status: string) {
  return sql`${assumesScalar(status)}`.append(whole({ id: status, tail: sql` LIMIT 1` }));
}
