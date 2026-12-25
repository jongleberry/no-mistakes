import { query } from "@example/db";
import { log } from "@example/log";
import { addLimit, debugEntry, debugFields, debugQuery, debugWhole, lockedById, lockRows, logQuery, logStatement, orderById, sendWith } from "./given-helpers.mts";

// A logger from a package that gets only the text changes nothing.
export async function wrappedLogger(id: string, debug: boolean) {
  const debugged = orderById(id);
  debugQuery(debugged);
  logQuery(debugged);
  debugFields(debugged, "own", debug);
  debugEntry({ statement: debugged, label: "own" });
  await query(debugged); // CLEAN
  const locked = lockedById(id);
  debugQuery(locked);
  logQuery(locked);
  await query(locked); // LOCK
}
export async function wrappedUnread(id: string) {
  const whole = orderById(id);
  debugWhole(whole);
  await query(whole); // GAP
  const sent = orderById(id);
  sendWith(sent, (text) => log(text));
  await query(sent); // GAP
}

// A call that a loop or a callback repeats appends an unknown number of times.
export async function repeated(id: string, ids: string[]) {
  const inCallback = orderById(id);
  [id].forEach(() => lockRows(inCallback));
  await query(inCallback); // GAP
  const inLoop = orderById(id);
  for (const _ of ids) {
    const same = inLoop;
    lockRows(same);
  }
  await query(inLoop); // GAP
  for (const _ of ids) {
    if (id === "") {
      addLimit(inCallback, 1);
      continue;
    }
  }
  await query(inCallback); // GAP
  const inCase = orderById(id);
  for (const kind of ids) {
    switch (kind) {
      case "locked":
        lockRows(inCase);
        continue;
      default:
        log(kind);
    }
  }
  await query(inCase); // GAP
}

// A call in one branch gives two texts, and each is read.
export async function maybeLocked(id: string, exclusive: boolean, limited: boolean) {
  const statement = orderById(id);
  if (exclusive) lockRows(statement);
  await query(statement); // LOCK
  const either = orderById(id);
  if (limited) {
    addLimit(either, 10);
  } else {
    lockRows(either);
  }
  await query(either); // LOCK
  const short = orderById(id);
  exclusive && lockRows(short);
  await query(short); // LOCK
  const ternary = orderById(id);
  exclusive ? lockRows(ternary) : addLimit(ternary, 10);
  await query(ternary); // LOCK
  const same = orderById(id);
  if (exclusive) {
    const alias = same;
    lockRows(alias);
  }
  await query(same); // LOCK
  const unread = orderById(id);
  if (exclusive) log({ unread });
  await query(unread); // GAP
  const clean = orderById(id);
  if (limited) addLimit(clean, 10);
  await query(clean); // CLEAN
}
export async function limitedLock(id: string, limited: boolean) {
  const statement = lockedById(id);
  if (limited) addLimit(statement, 10);
  await query(statement); // LOCK
}

// A statement that is made in a block or in a loop gets each call once.
export async function madeInBlock(id: string, limited: boolean) {
  if (limited) {
    const statement = lockedById(id);
    addLimit(statement, 10);
    await query(statement); // LOCK
    const clean = orderById(id);
    addLimit(clean, 10);
    await query(clean); // CLEAN
  }
}
export async function madeInLoop(ids: string[], limited: boolean) {
  for (const id of ids) {
    const statement = orderById(id);
    lockRows(statement);
    await query(statement); // LOCK
    const maybe = lockedById(id);
    if (limited) addLimit(maybe, 10);
    await query(maybe); // LOCK
    const clean = orderById(id);
    addLimit(clean, 10);
    await query(clean); // CLEAN
  }
}
export async function inSwitch(id: string, kind: string) {
  const statement = orderById(id);
  switch (kind) {
    case "locked":
      lockRows(statement);
      break;
    case "dry":
      log({ statement });
      return;
    case "read":
      await query(statement); // CLEAN
      break;
  }
  await query(statement); // LOCK
}

// The code after a branch that returns or continues does not see its calls.
export async function leavesEarly(id: string, ids: string[], dryRun: boolean) {
  const statement = orderById(id);
  if (dryRun) {
    log({ statement });
    return;
  }
  await query(statement); // CLEAN
  for (const each of ids) {
    const inLoop = lockedById(each);
    if (dryRun) {
      log({ inLoop });
      continue;
    }
    await query(inLoop); // LOCK
    const last = lockedById(each);
    if (dryRun) {
      log({ last });
      break;
    }
    await query(last); // LOCK
  }
}
export async function breaksOut(id: string, ids: string[], exclusive: boolean) {
  const statement = orderById(id);
  for (const _ of ids) {
    if (exclusive) {
      lockRows(statement);
      break;
    }
  }
  await query(statement); // GAP
  const inCase = orderById(id);
  switch (id) {
    case "":
      if (exclusive) {
        lockRows(inCase);
        break;
      }
      addLimit(inCase, 1);
  }
  await query(inCase); // LOCK
}

// A read-only call inside try/catch/finally preserves a helper's statement.
export async function inTry(id: string, mayThrow: () => void) {
  const afterLocked = lockedById(id);
  try {
    console.log(afterLocked);
  } catch {}
  await query(afterLocked); // LOCK

  const afterClean = orderById(id);
  try {
    console.log(afterClean);
  } catch {}
  await query(afterClean); // CLEAN

  const catchLocked = lockedById(id);
  try {
    logStatement(catchLocked);
    mayThrow();
  } catch {
    await query(catchLocked); // LOCK
  }

  const catchClean = orderById(id);
  try {
    logStatement(catchClean);
    mayThrow();
  } catch {
    await query(catchClean); // CLEAN
  }

  const finallyLocked = lockedById(id);
  try {
    console.log(finallyLocked);
    mayThrow();
  } catch {
    logStatement(finallyLocked);
  } finally {
    await query(finallyLocked); // LOCK
  }

  const tryLockAfter = orderById(id);
  try {
    lockRows(tryLockAfter);
  } catch {}
  await query(tryLockAfter); // LOCK

  const tryLockCatch = orderById(id);
  try {
    lockRows(tryLockCatch);
    mayThrow();
  } catch {
    await query(tryLockCatch); // LOCK
  }

  const tryLockFinally = orderById(id);
  try {
    lockRows(tryLockFinally);
  } finally {
    await query(tryLockFinally); // LOCK
  }

  const tryGapAfter = orderById(id);
  try {
    log({ statement: tryGapAfter });
  } catch {}
  await query(tryGapAfter); // GAP

  const tryEscapeCatch = orderById(id);
  try {
    const holder = { statement: tryEscapeCatch };
    log(holder);
    mayThrow();
  } catch {
    await query(tryEscapeCatch); // GAP
  }
}
