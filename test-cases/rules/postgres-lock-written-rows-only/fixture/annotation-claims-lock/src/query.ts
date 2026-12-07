import { beginTransaction, lockQuery, query } from "@example/db";
import { lockHelper, lockThenWriteHelper, lockValidHelper, readHelper } from "./helper";

// Flagged: leading query annotation claims a lock without taking one
await query("/* lockParent */ SELECT id FROM parents WHERE id = $1");
await query("/* SQLLockProject */ SELECT 1");

// Accepted: statement actually takes a row lock, table lock, or advisory lock
await query("/* lockParent */ SELECT id FROM parents WHERE id = $1 FOR UPDATE");
await query("/* lockParent */ SELECT pg_advisory_xact_lock(id) FROM parents WHERE id = $1");
await query("/* lockParent */ SELECT pg_catalog.pg_advisory_lock(1)");
await query("/* lockParent */ LOCK TABLE parents IN SHARE MODE");

// Flagged: single-query function whose declared name claims a lock
export async function lockProject() {
  return query("SELECT id FROM projects WHERE id = $1");
}

// Accepted: multi-query function whose name claims a lock
export async function lockThenWriteProject() {
  await query("SELECT id FROM projects WHERE id = $1 FOR UPDATE");
  await query("UPDATE projects SET archive = true WHERE id = $1");
}

// Flagged: ternary variant annotations
export async function chooseProject() {
  await query(process.env.UPDATED ? "/* lockPair */ SELECT 1" : "/* lockPair */ SELECT 2");
}

// Flagged: same-named single-query functions in separate blocks
if (process.env.UPDATED) {
  async function lockRecord() {
    return query("SELECT id FROM records WHERE id = 1");
  }
  await lockRecord();
} else {
  async function lockRecord() {
    return query("SELECT id FROM records WHERE id = 2");
  }
  await lockRecord();
}

// Flagged: executor callee name claims a lock without taking one
await lockQuery("SELECT id FROM parents WHERE id = $1");

// Accepted: non-word-boundary "lock" substrings, anonymous/arrow functions, and line suppression
await query("/* clockCheck */ SELECT 1");
await query("/* unlockParent */ SELECT 1");
await query("/* readLocks */ SELECT 1");
const lockAnonymous = async function () {
  return query("SELECT 1");
};
const lockArrow = async () => query("SELECT 1");
await lockAnonymous();
await lockArrow();

// no-mistakes-disable-next-line postgres-lock-written-rows-only
await query("/* lockSuppressed */ SELECT 1");

// Accepted: nested callback inside a named function does not inherit lock claim
export function lockFactory() {
  return async () => query("SELECT 1");
}

// Flagged once on the direct query only; nested callback does not change direct query count
export async function lockWithNestedCallback() {
  const inner = async () => query("SELECT 1");
  await inner();
  return query("SELECT 2");
}

// Flagged: unexecuted locks in unused CTE or PREPARE do not satisfy lock claim
await query("/* lockUnusedCte */ WITH unused AS (SELECT pg_advisory_xact_lock(1)) SELECT 1");
await query("/* lockPrepared */ PREPARE p AS SELECT pg_advisory_xact_lock(1)");

// Flagged: single-query function using computed template key; two-query variant accepted
export async function lockComputed() {
  const tx = await beginTransaction();
  return tx[`query`]("SELECT 1");
}

export async function lockComputedTwo() {
  const tx = await beginTransaction();
  await tx[`query`]("SELECT id FROM parents FOR UPDATE");
  return tx.query("UPDATE parents SET active = true WHERE id = 1");
}

// Transaction helpers: lockHelper flagged once in helper.ts; lockWrappingRead flagged at caller
export async function runHelpers(id: string) {
  const tx = await beginTransaction();
  await lockHelper(tx.query, id);
  await lockValidHelper(tx.query, id);
  await lockThenWriteHelper(tx.query, id);
}

export async function lockWrappingRead(id: string) {
  const tx = await beginTransaction();
  await readHelper(tx.query, id);
}

// Accepted: uppercase derivative tokens (LOCKED_ROWS) and FROM-clause advisory locks
await query("/* LOCKED_ROWS */ SELECT 1");
await query("/* lockParent */ SELECT * FROM pg_advisory_xact_lock(1)");

// Accepted: advisory unlock and nested callback lock satisfy caller claim
export async function releaseLock(id: number) {
  return query("SELECT pg_advisory_unlock($1)", [id]);
}

await query("/* releaseLock */ SELECT pg_catalog.pg_advisory_unlock_all()");

declare function runInSavepoint<T>(fn: () => Promise<T>): Promise<T>;

export async function lockAccount(id: number) {
  const locked = await runInSavepoint(() =>
    query("SELECT id FROM parents WHERE id = $1 FOR UPDATE", [id]),
  );
  const existing = await query("SELECT id FROM parents WHERE id = $1", [id]);
  return { locked, existing };
}
