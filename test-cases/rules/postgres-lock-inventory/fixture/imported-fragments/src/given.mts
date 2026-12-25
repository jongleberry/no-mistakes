import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import { log, logger } from "@example/log";
import {
  appendTail,
  asyncMutate,
  buildOptions,
  callContextMethod,
  checkStartsWith,
  countOf,
  debugLocal,
  destructuredLog,
  Locker,
  lockedById,
  lockedOrderWithTry,
  lockRows,
  lockTail,
  lockWhen,
  logEntry,
  logEntryWithContext,
  loggedInside,
  logJson,
  logMappedValues,
  logQueryTrimmed,
  logReplaced,
  logStatement,
  logStrings,
  logTextShape,
  logUnion,
  logWholeContext,
  logWithContext,
  logWithContextAsync,
  mutateInCallback,
  orderById,
  orderColumns,
  orderWithDestructureDefault,
  orderWithTryMetrics,
  orderWithTryThrow,
  orderWithTryTrack,
  passThrough,
  recordMetrics,
  throwAndMutate,
  tryLogQuery,
} from "./given-helpers.mts";

function lockHere(statement: SQLStatement) {
  statement.append(sql` FOR UPDATE`); // LOCK
}
type Options = { label: string };

// A call that can be read is followed to the lock it appends.
export async function followed(id: string) {
  const direct = orderById(id);
  lockRows(direct);
  await query(direct); // LOCK
  const flagged = orderById(id);
  lockWhen(flagged, true);
  await query(flagged); // LOCK
  const tailed = orderById(id);
  const tail = sql` FOR UPDATE`; // LOCK
  appendTail(tailed, tail);
  await query(tailed);
  const first = orderById(id);
  const second = first;
  lockRows(second);
  await query(first); // LOCK
}
export async function eitherWay(id: string, exclusive: boolean) {
  const statement = orderById(id);
  lockWhen(statement, exclusive);
  await query(statement); // LOCK
}
export async function afterAppend(id: string) {
  const statement = orderById(id);
  statement.append(sql` ORDER BY id`);
  lockRows(statement);
  await query(statement); // LOCK
}
export async function unlockedTwin(id: string) {
  const statement = orderById(id);
  lockWhen(statement, false);
  await query(statement); // CLEAN
}

// A lock is listed where its text is written, here or in the helper.
export async function followedHere(id: string) {
  const statement = orderById(id);
  lockHere(statement);
  await query(statement);
}

// A call that cannot be read may have appended a lock.
export async function unread(id: string, options: Options) {
  const direct = orderById(id);
  log(direct);
  await query(direct); // GAP
  const inside = orderById(id);
  log({ statement: inside });
  await query(inside); // GAP
  const method = orderById(id);
  logger.info({ statement: method });
  await query(method); // GAP
  const listed = orderById(id);
  log([listed]);
  await query(listed); // GAP
  const property = orderById(id);
  lockTail({ tail: property });
  await query(property); // GAP
  const spread = orderById(id);
  lockTail({ ...options, tail: spread });
  await query(spread); // GAP
  const held = orderById(id);
  const entry = { tail: held };
  lockTail(entry);
  await query(held); // GAP
  const appended = orderById(id);
  appended.append(sql` ORDER BY id`);
  log({ statement: appended });
  await query(appended); // GAP
  const optional = orderById(id);
  log?.(optional);
  await query(optional); // GAP
  const used = orderById(id);
  const size = log(used);
  await query(used, size); // GAP
  const unknownTail = orderById(id);
  appendTail(unknownTail, orderById(id));
  await query(unknownTail); // GAP
}
export async function shadowed(id: string, lockRows: (value: unknown) => void, console: { log(value: unknown): void }) {
  const statement = orderById(id);
  lockRows(statement);
  await query(statement); // GAP
  const printed = orderById(id);
  console.log(printed);
  await query(printed); // GAP
}
export async function maybeLocked(id: string, exclusive: boolean) {
  const statement = orderById(id);
  if (exclusive) lockRows(statement);
  await query(statement); // LOCK
  const inCallback = orderById(id);
  [id].forEach(() => lockRows(inCallback));
  await query(inCallback); // GAP
}
// An ordinary logger only reads the statement.
export async function logged(id: string, debug: boolean) {
  const printed = orderById(id);
  console.log(printed);
  console.log("statement", { printed });
  await query(printed); // CLEAN
  const own = orderById(id);
  logStatement(own);
  logEntry({ statement: own, label: "own" });
  if (debug) logStatement(own);
  await query(own); // CLEAN
  const each = orderById(id);
  for (const label of ["first", "second"]) {
    logEntry({ statement: each, label });
    await query(each); // CLEAN
  }
  const text = orderById(id);
  log(text.text);
  logger.info({ text: text.text, id });
  await query(text); // CLEAN
  const params = orderById(id);
  logger.info({ text: params.text, values: params.values });
  await query(params); // CLEAN
  const lockedParams = lockedById(id);
  logger.info({ text: lockedParams.text, values: lockedParams.values });
  await query(lockedParams); // LOCK
  const sqlProp = orderById(id);
  console.log(sqlProp.text, sqlProp.values);
  logger.info(sqlProp.sql);
  await query(sqlProp); // CLEAN
  const computed = orderById(id);
  logger.info(computed["values"], computed["sql"]);
  await query(computed); // CLEAN
  await query(loggedInside(id)); // LOCK
}
export async function loggedOnFailure(id: string) {
  const statement = orderById(id);
  try {
    await query(statement); // CLEAN
  } catch (error) {
    log({ statement });
    throw error;
  }
}
export async function loggedInOtherBranch(id: string, dryRun: boolean) {
  const statement = orderById(id);
  if (dryRun) {
    log({ statement });
  } else {
    await query(statement); // CLEAN
  }
}

// An executor and a copy leave the statement alone, and so does a later call.
export async function reused(id: string) {
  const statement = orderById(id);
  await query(statement); // CLEAN
  countOf(statement);
  await query(statement); // CLEAN
  lockRows(statement);
}
export async function copied(id: string) {
  const extra = orderById(id);
  const statement = sql`SELECT 1; `;
  statement.append(extra);
  await query(extra); // CLEAN
}

// A string is copied by value, so no call can change it.
export async function columns() {
  const names = orderColumns();
  log({ names });
  await query("SELECT " + names + " FROM orders FOR UPDATE"); // LOCK
}

// Read-only wrappers over a helper's statement change nothing.
export async function readOnlyWrappers(id: string) {
  const replaced = orderById(id);
  logReplaced(replaced);
  await query(replaced); // CLEAN
  const trimmed = orderById(id);
  logQueryTrimmed(trimmed);
  checkStartsWith(trimmed);
  await query(trimmed); // CLEAN
  const local = orderById(id);
  debugLocal(local);
  destructuredLog(local);
  await query(local); // CLEAN
  const metrics = orderById(id);
  await recordMetrics(metrics);
  await query(metrics); // CLEAN
  const tried = orderById(id);
  tryLogQuery(tried);
  logMappedValues(tried);
  await query(tried); // CLEAN
  const json = orderById(id);
  logJson(json);
  logger.debug(JSON.stringify(json));
  await query(json); // CLEAN
}

export async function mutatingWrappers(id: string) {
  const inCb = orderById(id);
  mutateInCallback(inCb);
  await query(inCb); // GAP
  const thrown = orderById(id);
  throwAndMutate(thrown);
  await query(thrown); // GAP
  const strings = orderById(id);
  logStrings(strings);
  await query(strings); // GAP
  const asyncOne = orderById(id);
  await asyncMutate(asyncOne);
  await query(asyncOne); // GAP
}

// Helpers that call a function using `try` or destructuring with a default stay readable.
export async function helpersWithTry(id: string) {
  const order = { id };
  await query(lockedOrderWithTry(order)); // LOCK
  await query(orderWithTryTrack(order)); // CLEAN
  await query(orderWithTryThrow(order)); // CLEAN
  await query(orderWithTryMetrics(order)); // CLEAN
  await query(orderWithDestructureDefault(order)); // CLEAN
}

// Read-only wrappers may also accept non-builder context parameters and union/shape statement types.
export async function contextWrappers(id: string, context: { requestId: string }, writer: { flush(text: string): void }) {
  const statement = orderById(id);
  logWithContext(statement, context);
  logUnion(statement);
  logTextShape(statement);
  logEntryWithContext({ statement, context });
  await logWithContextAsync(statement, context);
  await query(statement); // CLEAN
  const leaked = orderById(id);
  logWholeContext(leaked, { requestId: context.requestId, extra: leaked });
  await query(leaked); // GAP
  const called = orderById(id);
  callContextMethod(called, writer);
  await query(called); // GAP
}

// Unmodeled references to a helper's statement make it unresolved, like a literal sql statement.
export async function escapedHelperStatements(id: string) {
  const assignedProp = orderById(id);
  const options: { tail?: SQLStatement } = {};
  options.tail = assignedProp;
  lockTail(options as { tail: SQLStatement });
  await query(assignedProp); // GAP

  const memberArg = orderById(id);
  const held = { statement: memberArg };
  lockRows(held.statement);
  await query(memberArg); // GAP

  const memberAppend = orderById(id);
  const holder = { tail: memberAppend };
  holder.tail.append(sql` FOR UPDATE`);
  await query(memberAppend); // GAP

  const wrapped = orderById(id);
  const built = buildOptions(wrapped);
  lockTail(built);
  await query(wrapped); // GAP

  const relayed = orderById(id);
  const alias = passThrough(relayed);
  lockRows(alias);
  await query(relayed); // GAP

  const looped = orderById(id);
  const other = orderById(id);
  for (const each of [looped, other]) lockRows(each);
  await query(looped); // GAP

  const arrayCb = orderById(id);
  [arrayCb].forEach(lockRows);
  await query(arrayCb); // GAP

  const constructed = orderById(id);
  new Locker(constructed).lock();
  await query(constructed); // GAP

  const stringsProp = orderById(id);
  log(stringsProp.strings);
  await query(stringsProp); // GAP

  // A string-returning helper is copied by value, so storing it in an object stays read.
  const names = orderColumns();
  const strOptions: { names?: string } = {};
  strOptions.names = names;
  log(strOptions);
  await query("SELECT " + names + " FROM orders FOR UPDATE"); // LOCK
}
