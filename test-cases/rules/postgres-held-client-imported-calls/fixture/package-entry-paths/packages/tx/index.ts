import { Pool, type PoolClient } from "pg";

const pool = new Pool();

// Configured by package name. Its callers hold the callback, so it is quiet here.
export async function withTx(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}

// The same entry name configures this as a transaction factory.
export async function beginTx(db: Pool) {
  const client = await db.connect();
  await client.query("BEGIN");
  return {
    query: (sql: string) => client.query(sql),
    commit: async () => {
      await client.query("COMMIT");
      client.release();
    },
    rollback: async () => {
      await client.query("ROLLBACK");
      client.release();
    },
  };
}

export async function sameFileHelper(url: string) {
  await withTx(pool, async () => {
    await fetch(url); // reported
    await pool.query("SELECT 1"); // reported
  });
}

export async function sameFileHelperClean(url: string) {
  await withTx(pool, async (client) => {
    await client.query("SELECT 1");
  });
  await fetch(url);
}

export async function sameFileFactory(url: string) {
  const tx = await beginTx(pool);
  await fetch(url); // reported
  await pool.query("SELECT 1"); // reported
  await tx.commit();
}

export async function sameFileFactoryClean(url: string) {
  const tx = await beginTx(pool);
  await tx.query("SELECT 1");
  await tx.commit();
  await fetch(url);
}
