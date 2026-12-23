import { beginTransaction } from "@acme/db";

export async function rollbackInFinally() {
  await using transaction = await beginTransaction();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function disposeOnly() {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
}

export async function straightLineRollback() {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  await transaction.rollback();
}

export async function rollbackStatement() {
  await using transaction = await beginTransaction();
  await transaction("EXPLAIN ANALYZE DELETE FROM users");
  await transaction("ROLLBACK");
}

export async function clientRollbackInFinally() {
  await using transaction = await beginTransaction();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.client.query("ROLLBACK");
  }
}
