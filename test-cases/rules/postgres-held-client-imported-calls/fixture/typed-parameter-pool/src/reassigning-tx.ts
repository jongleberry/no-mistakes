import type { Pool, PoolClient } from "pg";

declare const fallback: Pool;

// The configured helper assigns its pool again. Its callers still hold the callback.
export async function withFallback(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  db = db ?? fallback;
  const client = await db.connect();
  await fn(client);
  client.release();
}

export async function notConfigured(db: Pool, fn: (tx: PoolClient) => Promise<void>) {
  db = db ?? fallback;
  const client = await db.connect();
  await fn(client);
  client.release();
}
