import type { Pool, PoolClient } from "pg";

// Configured by package name. Its callers hold the callback, so it is quiet here.
export async function withTx(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}

// Configured through src/tx-alias.ts, which re-exports it from the package.
export async function withAliasTx(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}

// Not configured, so no caller holds its callback and it is judged here.
export async function unlisted(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  const client = await db.connect();
  await fn(client);
  client.release();
}
