import { beginHeld, beginUnlisted } from "@acme/db";

export async function commitAfterWrite() {
  await using transaction = await beginHeld();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  await transaction.commit();
}

export async function commitInOneBranch(done: boolean) {
  await using transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    if (done) await transaction.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function returnBeforeRollback(skip: boolean) {
  await using transaction = await beginHeld();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  if (skip) return;
  await transaction.rollback();
}

export async function rollbackOnOtherHandle() {
  await using transaction = await beginHeld();
  await using other = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await other.rollback();
  }
}

export async function unconfiguredFactory() {
  await using transaction = await beginUnlisted();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}
