import sql, { type SQLStatement } from "sql-template-strings";
import { logger } from "@example/log";

export type Context = { requestId: string; extra?: unknown };
type OrderOpts = { id: string; status?: string; exclusive?: boolean };

// --- SQL-producing helpers: one, several, optional, object, default (no branch / branch) ---

export function onePlain(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id}`;
}
export function onePlainLocked(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} FOR UPDATE`;
}
export function oneBranch(id: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (id) statement.append(sql` AND active = true`);
  return statement;
}
export function oneBranchLocked(id: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (id) statement.append(sql` AND active = true`);
  return statement.append(sql` FOR UPDATE`);
}

export function severalPlain(id: string, status: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status}`;
}
export function severalPlainLocked(id: string, status: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status} FOR UPDATE`;
}
export function severalBranch(id: string, status: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement;
}
export function severalBranchLocked(id: string, status: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement.append(sql` FOR UPDATE`);
}

export function optionalPlain(id: string, status?: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status}`;
}
export function optionalPlainLocked(id: string, status?: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status} FOR UPDATE`;
}
export function optionalBranch(id: string, status?: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement;
}
export function optionalBranchLocked(id: string, status?: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement.append(sql` FOR UPDATE`);
}

export function orderBy({ id }: { id: string }) {
  return sql`SELECT id FROM orders WHERE id = ${id}`;
}
export function lockedOrderBy({ id }: { id: string }) {
  return sql`SELECT id FROM orders WHERE id = ${id} FOR UPDATE`;
}
export function filteredBy({ id, status }: OrderOpts) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement;
}
export function lockedFilteredBy({ id, status }: OrderOpts) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement.append(sql` FOR UPDATE`);
}
export function nextOrder({ id, exclusive }: { id: string; exclusive?: boolean }) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (exclusive) statement.append(sql` FOR UPDATE`);
  return statement;
}
export function wholeObjBranch(opts: OrderOpts) {
  const statement = sql`SELECT id FROM orders WHERE id = ${opts.id}`;
  if (opts.status) statement.append(sql` AND status = ${opts.status}`);
  return statement;
}
export function wholeObjBranchLocked(opts: OrderOpts) {
  const statement = sql`SELECT id FROM orders WHERE id = ${opts.id}`;
  if (opts.status) statement.append(sql` AND status = ${opts.status}`);
  return statement.append(sql` FOR UPDATE`);
}
export function ordersWhere({ id, tail }: { id: string; tail: SQLStatement }) {
  return sql`SELECT id FROM orders WHERE id = ${id}`.append(tail);
}

export function defaultPlain(id: string, status = "open") {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status}`;
}
export function defaultPlainLocked(id: string, status = "open") {
  return sql`SELECT id FROM orders WHERE id = ${id} AND status = ${status} FOR UPDATE`;
}
export function defaultBranch(id: string, status = "open") {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement;
}
export function defaultBranchLocked(id: string, status = "open") {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement.append(sql` FOR UPDATE`);
}
export function defaultObjBranch({ id, status = "open" }: OrderOpts = { id: "0" }) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement;
}
export function defaultObjBranchLocked({ id, status = "open" }: OrderOpts = { id: "0" }) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id}`;
  if (status) statement.append(sql` AND status = ${status}`);
  return statement.append(sql` FOR UPDATE`);
}
export function defaultFragObj({ id, tail = sql` ORDER BY id` }: { id: string; tail?: SQLStatement }) {
  return sql`SELECT id FROM orders WHERE id = ${id}`.append(tail);
}
export function defaultFragObjLocked({ id, tail = sql` FOR UPDATE` }: { id: string; tail?: SQLStatement }) {
  return sql`SELECT id FROM orders WHERE id = ${id}`.append(tail);
}

// --- Read-only wrappers: one, several, optional, object, default (no branch / branch) ---

export function wrapOne(statement: SQLStatement) {
  logger.debug(statement.text);
}
export function wrapOneBranch(statement: SQLStatement) {
  if (statement.text) logger.debug(statement.text);
}
export function wrapSeveral(statement: SQLStatement, context: Context) {
  logger.debug({ requestId: context.requestId, text: statement.text });
}
export function wrapSeveralBranch(statement: SQLStatement, context: Context) {
  if (context.requestId) logger.debug({ requestId: context.requestId, text: statement.text });
}
export function wrapOptional(statement: SQLStatement, context?: Context) {
  logger.debug({ requestId: context?.requestId, text: statement.text });
}
export function wrapOptionalBranch(statement: SQLStatement, context?: Context) {
  if (context?.requestId) logger.debug({ requestId: context.requestId, text: statement.text });
}
export function wrapObject({ statement, context }: { statement: SQLStatement; context: Context }) {
  logger.debug(context.requestId, statement.text);
}
export function wrapObjectBranch({ statement, context }: { statement: SQLStatement; context: Context }) {
  if (context.requestId) logger.debug(context.requestId, statement.text);
}
export function wrapWholeObject(entry: { statement: SQLStatement; context: Context }) {
  logger.debug(entry.context.requestId, entry.statement.text);
}
export function wrapWholeObjectBranch(entry: { statement: SQLStatement; context: Context }) {
  if (entry.context.requestId) logger.debug(entry.context.requestId, entry.statement.text);
}
export function wrapDefault(statement: SQLStatement, context: Context = { requestId: "none" }) {
  logger.debug(context.requestId, statement.text);
}
export function wrapDefaultBranch(statement: SQLStatement, context: Context = { requestId: "none" }) {
  if (context.requestId) logger.debug(context.requestId, statement.text);
}
export function wrapObjDefault({ statement, context = { requestId: "none" } }: { statement: SQLStatement; context?: Context }) {
  logger.debug(context.requestId, statement.text);
}
export function wrapObjDefaultBranch({ statement, context = { requestId: "none" } }: { statement: SQLStatement; context?: Context }) {
  if (context.requestId) logger.debug(context.requestId, statement.text);
}

// --- Unsafe / leaking wrapper twins ---

export function logWholeContext(statement: SQLStatement, context: Context) {
  logger.debug(context, statement.text);
}
export function badDefault(statement: SQLStatement, copy: unknown = statement) {
  logger.debug(copy, statement.text);
}
export function badFieldDefault({ statement, copy = statement }: { statement: SQLStatement; copy?: unknown }) {
  logger.debug(copy, statement.text);
}
