import sql, { type SQLStatement } from "sql-template-strings";

export interface GrantArgs {
  ownerId: string;
  subjectId: SQLStatement;
}

export function namedType({ ownerId, subjectId }: GrantArgs) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND subject_id = `.append(subjectId);
}

export function renamed({ ownerId: owner, "subjectId": subject }: GrantArgs) {
  return sql`SELECT id FROM members WHERE owner_id = ${owner} AND subject_id = `.append(subject);
}

export const arrow = ({ ownerId, subjectId }: GrantArgs) =>
  sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND subject_id = `.append(subjectId);

export function defaulted({ ownerId, tail = sql` FOR UPDATE` }: { ownerId: string; tail?: SQLStatement | undefined }) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId}`.append(tail);
}

export function emptyOptions({ tail = sql` FOR UPDATE` }: { tail?: SQLStatement } = {}) {
  return sql`SELECT id FROM members`.append(tail);
}

export function optional({ ownerId, tail }: { ownerId: string; tail?: SQLStatement }) {
  const statement = sql`SELECT id FROM members WHERE owner_id = ${ownerId}`;
  if (tail) statement.append(tail);
  return statement;
}

export function repeated({ lock }: { lock: boolean }) {
  const statement = sql`SELECT id FROM members`;
  if (!lock) statement.append(sql` ORDER BY id`);
  if (lock) statement.append(sql` FOR UPDATE`);
  return statement;
}

export function whole(args: GrantArgs) {
  return sql`SELECT id FROM members WHERE owner_id = ${args.ownerId} AND subject_id = `.append(args.subjectId);
}

export function positional(ownerId: string, subjectId: SQLStatement) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND subject_id = `.append(subjectId);
}

export function pair(owner: SQLStatement, subject: SQLStatement) {
  return sql`SELECT id FROM members WHERE owner_id = `.append(owner).append(sql` AND subject_id = `).append(subject);
}

export function every(conditions: SQLStatement[]) {
  const statement = sql`SELECT id FROM members WHERE true`;
  for (const condition of conditions) statement.append(sql` AND `).append(condition);
  return statement;
}

export function limited(statement: SQLStatement, limit: number) {
  return statement.append(sql` LIMIT ${limit}`);
}

export function filtered(statement: SQLStatement, { tail }: { tail: SQLStatement }) {
  statement.append(tail);
}

export function exits({ ownerId, tail }: { ownerId: string; tail?: SQLStatement }) {
  if (!ownerId) throw new Error("ownerId is required");
  const statement = sql`SELECT id FROM members WHERE owner_id = ${ownerId}`;
  if (!tail) return statement;
  return statement.append(tail);
}

export function unreachable({ tail }: { tail: SQLStatement }) {
  return sql`SELECT id FROM members`.append(tail);
  return sql`SELECT id FROM members FOR UPDATE`;
}

export function many({ a, b, c, d, e, tail }: Record<string, boolean> & { tail: SQLStatement }) {
  const statement = sql`SELECT id FROM members WHERE true`;
  if (a) statement.append(sql` AND a`);
  if (b) statement.append(sql` AND b`);
  if (c) statement.append(sql` AND c`);
  if (d) statement.append(sql` AND d`);
  if (e) statement.append(sql` AND e`);
  return statement.append(tail);
}

export function rest({ ownerId, ...others }: GrantArgs) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND subject_id = `.append(others.subjectId);
}

export function nested({ by: { subjectId } }: { by: { subjectId: SQLStatement } }) {
  return sql`SELECT id FROM members WHERE subject_id = `.append(subjectId);
}

export function tuple([owner, subject]: [SQLStatement, SQLStatement]) {
  return sql`SELECT id FROM members WHERE owner_id = `.append(owner).append(subject);
}

const key = "subjectId";
export function computed({ [key]: subject }: GrantArgs) {
  return sql`SELECT id FROM members WHERE subject_id = `.append(subject);
}

export function extends_({ tail }: { tail: SQLStatement }) {
  return tail.append(sql` FOR UPDATE`);
}

export function returnsIt({ tail }: { tail: SQLStatement }) {
  return tail;
}

export function isOpen({ status }: { status: string }) {
  const open = "open";
  return status === open;
}

declare const format: { print(text: string): void };
export function note({ label }: { label: string }) {
  const text = `note ${label}`;
  format.print(text);
}
