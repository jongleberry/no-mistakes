import sql from "sql-template-strings";
import { query } from "@example/db";
import { missing } from "./missing.mts";
import { addLock, addLockComputed, addLockLater, addLockNested, addLockRest, addLockText, addLockWhole, checkKind, checkLabel, printTail, relayLock, relayLockWhole, type Tail } from "./statement-helpers.mts";

// A helper called for its effect, with an object that a spread keeps partly
// unknown. When the helper cannot be run, the query stays unresolved unless
// the helper is known not to change SQL.
type Id = { id: string };
type Options = { kind: string; label: string };

declare function track(details: unknown): void;
const field = "tail";

function addLockHere({ tail }: Tail) {
  tail.append(sql` FOR UPDATE`);
}

function spreadFirst({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLock({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function spreadLast({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLock({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
// The same call again: its failure is read from the cache.
function spreadLastAgain({ id }: Id, options: Options) {
  const tail = sql` LIMIT 2`;
  addLock({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function spreadHere({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockHere({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function spreadHereLast({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockHere({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function computedAtCall({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLock({ ...options, [field]: tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function computedInHelper({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockComputed({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function throughSecondHelper({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  relayLock({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function throughSecondHelperLast({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  relayLock({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function throughWholeObject({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  relayLockWhole({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function wholeObject({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockWhole({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function plainText({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockText({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function restPattern({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockRest({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function nestedPattern({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockNested({ by: { tail }, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function insideCallback({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  addLockLater({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function fromVariable({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  const details = { tail, ...options };
  addLock(details);
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function onOneBranch({ id }: Id, options: Options, lock: boolean) {
  const tail = sql` LIMIT 1`;
  if (lock) addLock({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function withoutBody({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  track({ ...options, tail });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function withoutModule({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  missing({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}
function printed({ id }: Id, options: Options) {
  const tail = sql` LIMIT 1`;
  printTail({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}

export async function changes(id: string, options: Options, lock: boolean) {
  await query(spreadFirst({ id }, options)); // GAP
  await query(spreadLast({ id }, options)); // GAP
  await query(spreadLastAgain({ id }, options)); // GAP
  await query(spreadHere({ id }, options)); // GAP
  await query(spreadHereLast({ id }, options)); // GAP
  await query(computedAtCall({ id }, options)); // GAP
  await query(computedInHelper({ id }, options)); // GAP
  await query(throughSecondHelper({ id }, options)); // GAP
  await query(throughSecondHelperLast({ id }, options)); // GAP
  await query(throughWholeObject({ id }, options)); // GAP
  await query(wholeObject({ id }, options)); // GAP
  await query(plainText({ id }, options)); // GAP
  await query(restPattern({ id }, options)); // GAP
  await query(nestedPattern({ id }, options)); // GAP
  await query(insideCallback({ id }, options)); // GAP
  await query(fromVariable({ id }, options)); // GAP
  await query(onOneBranch({ id }, options, lock)); // GAP
  await query(withoutBody({ id }, options)); // GAP
  await query(withoutModule({ id }, options)); // GAP
  await query(printed({ id }, options)); // GAP
}

function checkHere({ label }: Options) {
  if (!label) throw new Error("label is required");
}
function checked({ id, tail }: Id & Tail, options: Options) {
  checkLabel(options);
  checkHere({ ...options });
  checkKind({ ...options, tail });
  checkKind({ tail, ...options });
  return sql`SELECT id FROM t WHERE id = ${id}`.append(tail);
}

export async function reads(id: string, options: Options) {
  await query(checked({ id, tail: sql` FOR UPDATE` }, options)); // LOCK
  await query(checked({ id, tail: sql` LIMIT 1` }, options)); // CLEAN
}
