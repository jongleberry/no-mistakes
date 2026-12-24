import sql, { type SQLStatement } from "sql-template-strings";
import { query } from "@example/db";
import { byId, byIdOrFail, byIdOrFailAlone, byIdOrNull, lockedList, lockedListAlone, plainList, tailed, type Filter } from "./kept-helpers.mts";

// `??` with a right side that throws keeps the path of a value that is set.
export async function required(id: string | undefined, all: boolean) {
  await query(byIdOrFail({ id, all })); // LOCK
  await query(byIdOrFailAlone(id, all)); // LOCK
  await query(byIdOrNull({ id, all })); // LOCK
  await query(byId({ id, all })); // CLEAN
}

// The helper hands its options to a function that cannot be found.
export async function lists(options: Filter) {
  await query(lockedList(options)); // LOCK
  await query(lockedListAlone(options)); // LOCK
  await query(plainList(options)); // CLEAN
}

export async function lockedBelow() {
  const tail = sql` LIMIT 1`;
  lock();
  await query(tailed({ tail })); // GAP
  function lock() {
    tail.append(sql` FOR UPDATE`);
  }
}
export async function lockedBelowByName() {
  const tail = sql` LIMIT 1`;
  const same = tail;
  lock();
  await query(tailed({ tail })); // GAP
  function lock() {
    same.append(sql` FOR UPDATE`);
  }
}
export async function lockedInCallback(ids: string[]) {
  const tail = sql` LIMIT 1`;
  ids.forEach(() => tail.append(sql` FOR UPDATE`));
  await query(tailed({ tail })); // GAP
}
export async function otherBelow() {
  const tail = sql` LIMIT 1`;
  const lockTail = sql` FOR SHARE`; // LOCK
  note();
  await query(tailed({ tail })); // CLEAN
  await query(tailed({ tail: lockTail }));
  function note() {
    const tail: SQLStatement = sql` LIMIT 2`;
    return tail;
  }
}
