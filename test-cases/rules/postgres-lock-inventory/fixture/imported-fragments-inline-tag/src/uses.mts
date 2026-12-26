import type { SQLStatement } from "sql-template-strings";
import { query, sql } from "@example/db";
import { appended, filtered, gated, listed, named, open, positional, scoped, spread, spreadAgain, spreadInside, spreadList, spreadOver } from "./fragments.mts";
import { appendedDefault, appendedWhole, filteredClean, filteredDefault, filteredInPlace, filteredKnown, filteredList, filteredResult, filteredWhole, filteredWholeKnown } from "./fragments.mts";
import { ordered, orderedAfterLog, orderedAfterLoggedValue, paged, pagedAfterLog, pickedAfterLog, tested } from "./fragments.mts";
import * as forward from "./forwarding.mts";
import { forwardAppended, forwardFiltered, forwardGated, forwardListed, forwardNamed, forwardPositional, forwardScoped, forwardSpread } from "./forwarding.mts";

export async function known() {
  await query(filtered({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(filtered({ filter: sql`active` })); // CLEAN
  await query(forwardFiltered({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(forwardFiltered({ filter: sql`active` })); // CLEAN
  await query(appended({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(appended({ filter: sql`active` })); // CLEAN
  await query(forwardAppended({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(forwardAppended({ filter: sql`active` })); // CLEAN
  await query(forwardPositional({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(forwardPositional({ filter: sql`active` })); // CLEAN
}

type Options = { ownerId: string; filter: SQLStatement };

// Each value that is not known is given to the helper directly, then through a
// helper that only forwards it. The annotated `ownerId` binds, so the known
// filter beside it keeps its lock.
export async function unknown(ownerId: string, given: SQLStatement, options: Options, status: string) {
  await query(scoped({ ownerId, filter: sql`active FOR UPDATE` })); // LOCK
  await query(forwardScoped({ ownerId, filter: sql`active FOR UPDATE` })); // LOCK
  await query(named({ ownerId, filter: given })); // GAP
  await query(forwardNamed({ ownerId, filter: given })); // GAP
  await query(appended({ filter: given })); // GAP
  await query(forwardAppended({ filter: given })); // GAP
  await query(forwardFiltered({ filter: given })); // GAP
  await query(forwardPositional({ filter: given })); // GAP
  await query(spread(options)); // GAP
  await query(forwardSpread(options)); // GAP
  await query(spreadAgain(options)); // GAP
  await query(spreadOver(options, options)); // GAP
  await query(spreadInside(options)); // LOCK
  await query(spreadList(options)); // GAP
  await query(listed([sql`active`, sql`owned FOR UPDATE`])); // GAP
  await query(forwardListed({ filters: [sql`active`, sql`owned FOR UPDATE`] })); // GAP
  await query(gated({ status })); // GAP
  await query(forwardGated({ status })); // GAP
  await query(filtered({ filter: sql`owner_id = ${ownerId}` })); // GAP
  await query(forward.forwardNamed(options)); // GAP
}

export async function defaults(listing: { kind: string }) {
  await query(ordered(listing)); // GAP
  await query(tested(listing)); // LOCK
  await query(paged(listing)); // GAP
  await query(orderedAfterLog(listing)); // GAP
  await query(orderedAfterLoggedValue(listing)); // GAP
  await query(pagedAfterLog(listing)); // GAP
  await query(pickedAfterLog(listing)); // GAP
}

export async function replaceable(options: Options & { tail: SQLStatement }) {
  await query(appendedDefault(options)); // GAP
  await query(appendedWhole(options)); // GAP
  await query(filteredDefault(options)); // GAP
  await query(filteredWhole(options)); // GAP
  await query(filteredInPlace(options)); // GAP
  await query(filteredList(options)); // GAP
  await query(filteredResult(options.ownerId)); // GAP
}
export async function knownInModule() {
  await query(filteredKnown()); // LOCK
  await query(filteredClean()); // CLEAN
  await query(filteredWholeKnown()); // LOCK
}

function filteredHere({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
export async function inThisFile(id: string, options: Options) {
  await query(filteredHere({ filter: sql`active FOR UPDATE` })); // LOCK
  await query(filteredHere({ filter: sql`active` })); // CLEAN
  await query(filteredHere({ filter: sql`active FOR UPDATE`, ...options })); // GAP
}

// One part of the query only assumes that `given` is not SQL. The other part
// can be read, which must not make the whole query read as clean.
function mixed(given: SQLStatement) {
  const statement = sql`SELECT id FROM members WHERE ${given}`;
  return statement.append(open({ filter: sql` AND active` }));
}
function mixedForward(given: SQLStatement) {
  const statement = positional(given);
  return statement.append(open({ filter: sql` AND active` }));
}
export async function together(ownerId: string, given: SQLStatement) {
  await query(mixed(given)); // GAP
  await query(mixedForward(given)); // GAP
  await query(sql`SELECT 1 WHERE EXISTS (`.append(positional(given)).append(open({ filter: sql` AND active)` }))); // GAP
  await query(sql`SELECT 1 WHERE owner_id = ${ownerId}`.append(open({ filter: sql` AND active` }))); // GAP
  await query(sql`SELECT 1 WHERE owned`.append(open({ filter: sql` AND active FOR UPDATE` }))); // LOCK
  await query(sql`SELECT 1 WHERE owned`.append(open({ filter: sql` AND active` }))); // CLEAN
}
