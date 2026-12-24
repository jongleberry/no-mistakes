import sql, { type SQLStatement } from "sql-template-strings";
import { log } from "@example/log";
import type { Options } from "./skipped-helpers.mts";
import { BY_NAME } from "./statement-helpers.mts";

// The caller may replace these defaults. This tag binds every value, so none of
// them can change the text. The skipped `log(options)` is not given a default.
export function defaultOrder(options: Options) {
  log(options);
  const settings = { order: sql`created_at DESC`, ...options };
  return sql`SELECT id FROM t ORDER BY ${settings.order} FOR UPDATE`;
}
export function defaultTested(options: Options) {
  log(options);
  const settings = { lock: sql`x`, ...options };
  if (settings.lock) return sql`SELECT id FROM t FOR UPDATE`;
  return sql`SELECT id FROM t FOR UPDATE NOWAIT`;
}
export function defaultCompared(options: Options) {
  log(options);
  const settings = { lock: sql`x`, ...options };
  if (settings.lock == null) return sql`SELECT id FROM t FOR UPDATE`;
  return sql`SELECT id FROM t FOR UPDATE NOWAIT`;
}
function page(options: Options & { order: unknown }) {
  return sql`SELECT id FROM t ORDER BY ${options.order} FOR UPDATE`;
}
export function defaultForwarded(options: Options) {
  log(options);
  return page({ order: sql`created_at DESC`, ...options });
}
function ordered(order: unknown) {
  return sql`SELECT id FROM t ORDER BY ${order} FOR UPDATE`;
}
export function defaultPassed(options: Options) {
  log(options);
  const settings = { order: sql`created_at DESC`, ...options };
  return ordered(settings.order);
}
export function defaultFallback(options: Options, other: string) {
  log(options);
  const settings = { order: sql`created_at DESC`, ...options };
  return sql`SELECT id FROM t ORDER BY ${settings.order ?? other}, ${settings.order || other} FOR UPDATE`;
}
function pick(options: Options) {
  const settings = { order: sql`created_at DESC`, ...options };
  if (options.kind) return sql`id`;
  return settings.order;
}
export function defaultReturned(options: Options) {
  log(options);
  return sql`SELECT id FROM t ORDER BY ${pick(options)} FOR UPDATE`;
}
export function defaultNested(options: Options) {
  log(options);
  const settings = { paging: { order: sql`created_at DESC` }, ...options };
  const paging = { ...settings.paging };
  return sql`SELECT id FROM t ORDER BY ${paging.order} FOR UPDATE`;
}
function limited({ limit }: { limit?: number }) {
  return sql`SELECT id FROM t LIMIT ${limit} FOR UPDATE`;
}
export function defaultDestructured(options: Options) {
  const settings = { paging: { order: sql`x` }, ...options };
  return limited(settings.paging);
}
export function defaultMember(options: Options) {
  log(options);
  const settings = { paging: { order: sql`x` }, ...options };
  return sql`SELECT id FROM t LIMIT ${settings.paging.limit} FOR UPDATE`;
}

// Here a skipped call is given the default, which is still only bound.
export function loggedAfter(options: Options) {
  const settings = { order: sql`created_at DESC`, ...options };
  const statement = sql`SELECT id FROM t ORDER BY ${settings.order} FOR UPDATE`;
  log(settings);
  log(settings.order);
  return statement;
}
export function loggedSettings(options: Options) {
  const settings = { order: sql`created_at DESC`, ...options };
  log(settings);
  return sql`SELECT id FROM t ORDER BY ${settings.order} FOR UPDATE`;
}
export function forwardedAfterLog(options: Options) {
  const settings = { order: sql`created_at DESC`, ...options };
  log(settings);
  return page(settings);
}
function suffix(options: Options & { order: unknown }) {
  return sql` ORDER BY ${options.order} FOR UPDATE`;
}
export function addSuffix(statement: SQLStatement, options: Options) {
  log(options);
  statement.append(suffix({ ...options, order: statement }));
}

// Here the default is part of the text, and a skipped call is given it.
export function loggedDefault(options: Options) {
  const tail = sql` LIMIT 1`;
  const settings = { tail, ...options };
  log(settings.tail);
  return sql`SELECT id FROM t`.append(tail);
}
export function loggedFallback(options: Options, other: string) {
  const tail = sql` LIMIT 1`;
  const settings = { tail, ...options };
  log(settings.tail ?? other);
  return sql`SELECT id FROM t`.append(tail);
}
export function loggedNested(options: Options) {
  const tail = sql` LIMIT 1`;
  const settings = { paging: { tail }, ...options };
  log({ ...settings.paging });
  return sql`SELECT id FROM t`.append(tail);
}
function relayValue(value: unknown) {
  log(value);
}
export function relayedDefault(options: Options) {
  const tail = sql` LIMIT 1`;
  const settings = { tail, ...options };
  relayValue(settings.tail);
  return sql`SELECT id FROM t`.append(tail);
}
function pickTail(options: Options & { tail: unknown }) {
  if (options.kind) return sql` LIMIT 2`;
  return options.tail;
}
export function loggedPicked(options: Options) {
  const tail = sql` LIMIT 1`;
  log({ ...options, picked: pickTail({ tail, ...options }) });
  return sql`SELECT id FROM t`.append(tail);
}

// A constant of a module is bound in the same way.
const NEWEST = sql`created_at DESC`;
export function constantInPlace(options: Options) {
  const settings = { order: NEWEST, ...options };
  return sql`SELECT id FROM t ORDER BY ${settings.order} FOR UPDATE`;
}
export function constantForwarded(options: Options) {
  return page({ order: NEWEST, ...options });
}
export function importedForwarded(options: Options) {
  return page({ order: BY_NAME, ...options });
}
