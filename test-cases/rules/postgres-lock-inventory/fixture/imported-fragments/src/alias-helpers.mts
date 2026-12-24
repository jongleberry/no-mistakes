import sql, { type SQLStatement } from "sql-template-strings";

export interface Tail {
  tail: SQLStatement;
}
export interface Copy {
  copy: SQLStatement;
}

// The default runs when the value is undefined, which the call may not show.
export function defaultAppends({ tail, size = tail.append(sql` FOR UPDATE`) }: Tail & { size?: unknown }) {
  return sql`SELECT id FROM t WHERE size = ${size}`.append(tail);
}
export function defaultAppendsAlone(tail: SQLStatement, size: unknown = tail.append(sql` FOR UPDATE`)) {
  return sql`SELECT id FROM t WHERE size = ${size}`.append(tail);
}
export function defaultIsPlain({ tail, size = 10 }: Tail & { size?: number }) {
  return sql`SELECT id FROM t WHERE size = ${size}`.append(tail);
}
export function relayDefault({ tail, size }: Tail & { size?: unknown }) {
  return defaultAppends({ tail, size });
}
export function fallbackAppends({ id, extra }: { id: string; extra?: SQLStatement }) {
  const tail = sql` LIMIT 1`;
  extra ?? tail.append(" FOR UPDATE");
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}

// What is appended to the first argument also shows in a second one that holds
// the same statement.
export function lockFirst(first: SQLStatement, { copy }: Copy) {
  first.append(" FOR UPDATE");
  return sql`SELECT id FROM t`.append(copy);
}
export function lockFirstOfList(first: SQLStatement, parts: SQLStatement[]) {
  first.append(" FOR UPDATE");
  const statement = sql`SELECT id FROM t`;
  for (const part of parts) statement.append(part);
  return statement;
}
export function sameInObject({ id }: { id: string }) {
  const tail = sql` LIMIT 1`;
  const statement = lockFirst(tail, { copy: tail });
  return statement.append(sql` OFFSET ${id}`);
}
export function sameInVariable({ id }: { id: string }) {
  const tail = sql` LIMIT 1`;
  const held = { copy: tail };
  const statement = lockFirst(tail, held);
  return statement.append(sql` OFFSET ${id}`);
}
export function sameInList({ id }: { id: string }) {
  const tail = sql` LIMIT 1`;
  const statement = lockFirstOfList(tail, [tail]);
  return statement.append(sql` OFFSET ${id}`);
}
export function otherInObject({ id }: { id: string }) {
  const first = sql` LIMIT 1`;
  const copy = sql` LIMIT 1`;
  const statement = lockFirst(first, { copy });
  return statement.append(sql` OFFSET ${id}`);
}

// The object still holds the statement that is changed after the call.
function wrap(tail: SQLStatement) {
  return { text: tail || sql`` };
}
export function changedAfterWrap({ id }: { id: string }) {
  const tail = sql` LIMIT 1`;
  const wrapped = wrap(tail);
  tail.append(" FOR UPDATE");
  return sql`SELECT id FROM t WHERE id = ${id}`.append(wrapped.text);
}
