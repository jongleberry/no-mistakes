import sql, { type SQLStatement } from "sql-template-strings";
import { log, logger } from "@example/log";

export function orderById(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id}`;
}

export function tenantFilter(tenant: string) {
  return sql` WHERE tenant = ${tenant}`;
}

export function listAll() {
  return sql`SELECT id FROM orders`;
}

export function countAll() {
  return sql`SELECT count(*) FROM orders`;
}

export function lockFilter() {
  return sql` FOR UPDATE`;
}

export function orderColumns() {
  return "id, status";
}

export function lockRows(statement: SQLStatement) {
  statement.append(sql` FOR UPDATE`);
}

export function lockWhen(statement: SQLStatement, exclusive: boolean) {
  if (exclusive) {
    statement.append(sql` FOR UPDATE`);
  }
}

export function appendTail(statement: SQLStatement, tail: SQLStatement) {
  statement.append(tail);
}

export function lockTail({ tail }: { tail: SQLStatement }) {
  tail.append(sql` FOR UPDATE`);
}

export function logStatement(statement: SQLStatement) {
  console.log("query", statement.text);
}

export function logEntry(entry: { statement: SQLStatement; label: string }) {
  console.log(`${entry.label}: ${entry.statement.text}`);
}

export function countOf(statement: SQLStatement) {
  return sql`SELECT count(*) FROM (${statement}) AS matches`;
}

export function loggedInside(id: string) {
  const statement = sql`SELECT id FROM orders WHERE id = ${id} FOR UPDATE`;
  logStatement(statement);
  logEntry({ statement, label: "inside" });
  console.log({ statement });
  return statement;
}

export function lockedById(id: string) {
  return sql`SELECT id FROM orders WHERE id = ${id} FOR UPDATE`;
}

export function addLimit(statement: SQLStatement, limit: number) {
  statement.append(sql` LIMIT ${limit}`);
}

export function debugQuery(statement: SQLStatement) {
  logger.debug(statement.text);
}

export function logQuery(statement: SQLStatement) {
  log(statement.text);
}

export function debugFields(statement: SQLStatement, label: string, debug?: boolean) {
  if (debug) logger.debug({ text: statement.text, count: statement.values.length }, `query ${label}`, label);
}

export function debugEntry({ statement, label }: { statement: SQLStatement; label: string }) {
  logger.debug(label, statement.text);
}

export function debugWhole(statement: SQLStatement) {
  logger.debug({ statement });
}

export function sendWith(statement: SQLStatement, send: (text: string) => void) {
  send(statement.text);
}

export function logReplaced(statement: SQLStatement) {
  logger.debug(statement.text.replace(/\s+/g, " "));
}

export function logQueryTrimmed(statement: SQLStatement) {
  logger.debug(statement.text.trim());
}

export function checkStartsWith(statement: SQLStatement) {
  if (!statement.text.startsWith("SELECT")) throw new Error("unexpected");
}

export function debugLocal(statement: SQLStatement) {
  const text = statement.text;
  logger.debug(text.slice(0, 200));
}

export function destructuredLog(statement: SQLStatement) {
  const { text, values } = statement;
  logger.debug(text, values);
}

export async function recordMetrics(statement: SQLStatement) {
  await logger.debug(statement.text);
}

export function tryLogQuery(statement: SQLStatement) {
  try {
    logger.debug(statement.text);
  } catch (err) {
    logger.debug(err);
  }
}

export function logMappedValues(statement: SQLStatement) {
  logger.debug(statement.text, statement.values.map((v) => typeof v));
}

export function logJson(statement: SQLStatement) {
  logger.debug(JSON.stringify(statement));
}

export function mutateInCallback(statement: SQLStatement) {
  statement.values.map(() => statement.append(sql` FOR UPDATE`));
}

export function throwAndMutate(statement: SQLStatement) {
  try {
    throw statement;
  } catch (err) {
    logger.debug(err);
  }
}

export function logStrings(statement: SQLStatement) {
  const { strings } = statement;
  logger.debug(strings);
}

export async function asyncMutate(statement: SQLStatement) {
  statement.append(sql` FOR UPDATE`);
}

type Order = { id: string; status?: string };
type Context = { requestId: string; extra?: unknown };

function assertOrder(order: Order) {
  try {
    log(order);
  } catch {
    throw new Error("bad order");
  }
}

function tryTrackOrder(order: Order) {
  try {
    log(order);
  } catch {}
}

function tryMetricsOrder(order: Order) {
  try {
    logger.debug(order);
  } catch (e) {
    const message = "metrics failed";
    logger.debug(message, e);
  }
}

function countDestructuredOrder(order: Order) {
  const { id, status = "new" } = order;
  logger.debug(id, status);
}

export function lockedOrderWithTry(order: Order) {
  assertOrder(order);
  return sql`SELECT id FROM orders WHERE id = ${order.id} FOR UPDATE`;
}

export function orderWithTryTrack(order: Order) {
  tryTrackOrder(order);
  return sql`SELECT id FROM orders WHERE id = ${order.id}`;
}

export function orderWithTryThrow(order: Order) {
  assertOrder(order);
  return sql`SELECT id FROM orders WHERE id = ${order.id}`;
}

export function orderWithTryMetrics(order: Order) {
  tryMetricsOrder(order);
  return sql`SELECT id FROM orders WHERE id = ${order.id}`;
}

export function orderWithDestructureDefault(order: Order) {
  countDestructuredOrder(order);
  return sql`SELECT id FROM orders WHERE id = ${order.id}`;
}

export function logWithContext(statement: SQLStatement, context: Context) {
  logger.debug({ requestId: context.requestId, text: statement.text });
}

export function logWholeContext(statement: SQLStatement, context: Context) {
  logger.debug(context, statement.text);
}

export function logUnion(statement: SQLStatement | string) {
  logger.debug(statement.text);
}

export function logTextShape(statement: { text: string }) {
  logger.debug(statement.text);
}

export function logEntryWithContext({ statement, context }: { statement: SQLStatement; context: Context }) {
  logger.debug(context.requestId, statement.text);
}

export async function logWithContextAsync(statement: SQLStatement, context: Context) {
  await logger.debug({ requestId: context.requestId, text: statement.text });
}

export function callContextMethod(statement: SQLStatement, writer: { flush(text: string): void }) {
  writer.flush(statement.text);
}

export function buildOptions(statement: SQLStatement) {
  return { tail: statement };
}

export function passThrough(statement: SQLStatement) {
  return statement;
}

export class Locker {
  constructor(private readonly statement: SQLStatement) {}

  lock() {
    this.statement.append(sql` FOR UPDATE`);
  }
}
