import { getClient } from "@acme/db";

export async function cleanBeginWriteLaterRollback() {
  const client = await getClient();
  try {
    await client.query("BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 90");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeBeginWriteLaterCommit() {
  const client = await getClient();
  await client.query("BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 91");
  await client.query("COMMIT");
}

export async function cleanRollbackBeginAfterWrite() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 92");
    await client.query("ROLLBACK; BEGIN");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeCommitBeginAfterWrite() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 93");
    await client.query("COMMIT; BEGIN");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanTwoWritesBothRolledBack() {
  const client = await getClient();
  await client.query(
    "BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 94; ROLLBACK; BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 95; ROLLBACK",
  );
}

export async function unsafeTwoWritesFirstCommitted() {
  const client = await getClient();
  await client.query(
    "BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 96; COMMIT; BEGIN; EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 97; ROLLBACK",
  );
}
