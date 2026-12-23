import { beginTransaction } from "@acme/db";

export async function returnBeforeAnyRollback(skip: boolean) {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  if (skip) return;
}

export async function syncUsing() {
  using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function explicitAsyncDispose() {
  const transaction = await beginTransaction();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction[Symbol.asyncDispose]();
  }
}

export async function explicitDispose() {
  const transaction = await beginTransaction();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    transaction[Symbol.dispose]();
  }
}

export async function usingInBlock(rows: number[]) {
  {
    await using transaction = await beginTransaction();
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  }
  for (const row of rows) {
    await using transaction = await beginTransaction();
    await transaction("EXPLAIN ANALYZE DELETE FROM users WHERE id = $1", [row]);
    if (row > 1) break;
    if (row > 0) continue;
  }
}

export async function disposedAfterThrow() {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  throw new Error("after the plan");
}

export async function twoHandles() {
  await using first = await beginTransaction();
  await using second = await beginTransaction();
  await first("EXPLAIN ANALYZE DELETE FROM users");
  await second("EXPLAIN ANALYZE UPDATE users SET seen = true");
}
