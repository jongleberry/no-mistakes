import sql from "sql-template-strings";
import { query } from "@example/db";
import { checkedLock, insideObject, lockGiven, logged, loggedLock, mergedSpreads, orderedLock, overwritten, relayedFirst, relayedLast, relayGiven, returnedBesideText, returnedCopy, returnedList, returnedSame, returnedUnused, spreadFirst, spreadLast, spreadTwice, unusedLock, writtenLast, type Options } from "./skipped-helpers.mts";

// A call that cannot be run is not skipped when it is given the statement.
export async function reached(id: string, options: Options) {
  await query(spreadFirst(id, options)); // GAP
  await query(spreadLast(id, options)); // GAP
  await query(relayedFirst(id, options)); // GAP
  await query(relayedLast(id, options)); // GAP
  await query(spreadTwice(id, options, options)); // GAP
  await query(insideObject(id, options)); // GAP
}
export async function reachedThroughResult(options: Options) {
  await query(returnedSame(options)); // GAP
  await query(returnedCopy(options)); // GAP
  await query(returnedList()); // GAP
  await query(returnedBesideText()); // GAP
  await query(mergedSpreads(options, options)); // GAP
  await query(overwritten(options)); // GAP
}
export async function given(id: string, options: Options) {
  const statement = sql`SELECT id FROM t WHERE id = ${id}`;
  lockGiven(statement, options);
  await query(statement); // GAP
}
export async function givenThroughHelper(id: string, options: Options) {
  const statement = sql`SELECT id FROM t WHERE id = ${id}`;
  relayGiven(statement, options);
  await query(statement); // GAP
}

// Any other call that cannot be run is still skipped.
export async function notReached(id: string, options: Options) {
  await query(unusedLock(id, options)); // LOCK
  await query(loggedLock(id, options)); // LOCK
  await query(checkedLock(id, options)); // LOCK
  await query(orderedLock(options)); // LOCK
  await query(logged(id, options)); // CLEAN
  await query(returnedUnused(options)); // LOCK
  await query(writtenLast(options)); // LOCK
}
