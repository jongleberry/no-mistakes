import { beginHeld, beginTransaction, beginUnlisted } from "@acme/db";

export async function disposeNotDeclared() {
  await using transaction = await beginHeld();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function explicitDisposeNotDeclared() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction[Symbol.asyncDispose]();
    await transaction.rollback();
  }
}

export async function unconfiguredDisposal() {
  await using transaction = await beginUnlisted();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function commitThenDispose() {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  await transaction.commit();
}

export async function disposalOfOtherBinding() {
  await using other = await beginTransaction();
  const transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function commitInCatch() {
  await using transaction = await beginTransaction();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } catch {
    await transaction.commit();
  }
}
