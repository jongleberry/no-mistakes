import { getClient, type PoolClient } from "@acme/db";
import { withRolledBackTransaction } from "@acme/db/testing";
import { runRolledBack } from "./tx-helper";

export async function cleanRollbackHelper() {
  await withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 10");
  });
}

export async function unsafeCommitInsideHelper() {
  await withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 11");
    await tx.query("COMMIT");
  });
}

export async function unsafeDifferentClientInsideHelper() {
  const otherClient = await getClient();
  await withRolledBackTransaction(async (_tx: PoolClient) => {
    await otherClient.query("EXPLAIN ANALYZE INSERT INTO sample_jobs (id) VALUES (12)");
  });
}

export async function cleanRelativeRollbackHelper() {
  await runRolledBack("probe", async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 13");
  });
}

export async function unsafeShadowedHelperParam(
  withRolledBackTransaction: (fn: (tx: PoolClient) => Promise<void>) => Promise<void>,
) {
  await withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 14");
  });
}

export async function unsafeShadowedHelperLocal() {
  const withRolledBackTransaction = async (fn: (tx: PoolClient) => Promise<void>) => {
    const client = await getClient();
    await fn(client);
  };
  await withRolledBackTransaction(async (tx: PoolClient) => {
    await tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 15");
  });
}
