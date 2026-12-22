import { getClient } from "@acme/db";

export async function cleanTryFinally() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 1");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeNoTryFinally() {
  const client = await getClient();
  await client.query("BEGIN");
  await client.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 2");
  await client.query("ROLLBACK");
}

export async function unsafeDifferentClientRollback() {
  const client = await getClient();
  const otherClient = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 3");
  } finally {
    await otherClient.query("ROLLBACK");
  }
}

export async function cleanSameClientRollback() {
  const client = await getClient();
  const otherClient = await getClient();
  await client.query("BEGIN");
  try {
    await otherClient.query("SELECT 1");
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 3");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeEarlyReturnSkipsRollback(skip: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 4");
    if (skip) {
      return;
    }
    await client.query("ROLLBACK");
  } catch (err) {
    await client.query("ROLLBACK");
    throw err;
  }
}

export async function cleanEarlyReturnWithFinally(skip: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 4");
    if (skip) {
      return;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeCommitAfterExplain() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 5");
    await client.query("COMMIT");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeMethodCommit() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 6");
    await client.commit();
  } finally {
    await client.rollback();
  }
}

export async function cleanMethodRollback() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 6");
  } finally {
    await client.rollback();
  }
}
