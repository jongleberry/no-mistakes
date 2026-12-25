import type { Pool, PoolClient } from "pg";

// Configured by package name. Its callers hold the callback, so it is quiet here.
export async function withTx(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}

// Calls the helper beside it, so this callback holds a client too.
export async function sameFile(db: Pool, url: string) {
  await withTx(db, async () => {
    await fetch(url);
    await db.query("SELECT 1");
  });
}

// Configured through src/tx-alias.ts, which re-exports it from the package.
export async function withAliasTx(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}

// Configured by package name as a transaction factory.
export async function beginTx(db: Pool): Promise<PoolClient> {
  return db.connect();
}

// Not configured, so no caller holds its callback and it is judged here.
export async function unlisted(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}
