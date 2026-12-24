import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import { changedAfterWrap, defaultAppends, defaultAppendsAlone, defaultIsPlain, fallbackAppends, lockFirst, lockFirstOfList, otherInObject, relayDefault, sameInList, sameInObject, sameInVariable, type Copy } from "./alias-helpers.mts";

export async function defaults(id: string, size?: number, extra?: SQLStatement) {
  await query(defaultAppends({ tail: sql` LIMIT 1`, size })); // GAP
  await query(defaultAppendsAlone(sql` LIMIT 1`, size)); // GAP
  await query(relayDefault({ tail: sql` LIMIT 1`, size })); // GAP
  await query(fallbackAppends({ id, extra })); // GAP
  await query(defaultIsPlain({ tail: sql` FOR UPDATE`, size })); // LOCK
  await query(defaultIsPlain({ tail: sql` LIMIT 1`, size })); // CLEAN
}

function lockFirstHere(first: SQLStatement, { copy }: Copy) {
  first.append(" FOR UPDATE");
  return sql`SELECT id FROM t`.append(copy);
}
function held() {
  const tail = sql` LIMIT 1`;
  return lockFirst(tail, { copy: tail });
}
function heldHere() {
  const tail = sql` LIMIT 1`;
  return lockFirstHere(tail, { copy: tail });
}
function listed() {
  const tail = sql` LIMIT 1`;
  return lockFirstOfList(tail, [tail]);
}
function renamed() {
  const tail = sql` LIMIT 1`;
  const same = tail;
  return lockFirst(tail, { copy: same });
}
function renamedFirst() {
  const tail = sql` LIMIT 1`;
  const same = tail;
  return lockFirst(same, { copy: tail });
}
function others() {
  const first = sql` LIMIT 1`;
  const copy = sql` FOR SHARE`; // LOCK
  return lockFirst(first, { copy });
}
function othersClean() {
  const first = sql` LIMIT 1`;
  const copy = sql` LIMIT 1`;
  return lockFirst(first, { copy });
}

export async function same(id: string) {
  await query(held()); // GAP
  await query(heldHere()); // GAP
  await query(listed()); // GAP
  await query(renamed()); // GAP
  await query(renamedFirst()); // GAP
  await query(sameInObject({ id })); // GAP
  await query(sameInVariable({ id })); // GAP
  await query(sameInList({ id })); // GAP
  await query(changedAfterWrap({ id })); // GAP
  await query(others());
  await query(othersClean()); // CLEAN
  await query(otherInObject({ id })); // CLEAN
}
