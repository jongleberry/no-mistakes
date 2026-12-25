import type { Pool, PoolClient } from "pg";

import { pool } from "./db";

export async function fetchInHelper(url: string) {
  await withBelow(pool, async () => {
    await fetch(url); // held by the helper below
  });
}

export async function fetchAfterHelper(url: string) {
  await withBelow(pool, async () => {});
  await fetch(url);
}

export const withBelow = async (db: Pool, fn: (tx: PoolClient) => Promise<void>) => {
  const client = await db.connect();
  try {
    await fn(client);
  } finally {
    client.release();
  }
};
