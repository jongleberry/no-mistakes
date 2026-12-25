import type { Pool } from "pg";
import { withTransaction } from "./tx";

export async function countRows(pool: Pool, url: string) {
  const client = await pool.connect();
  try {
    await pool.query("SELECT 1");
    await fetch(url);
  } finally {
    client.release();
  }
}

export async function holdsAndCalls(pool: Pool, url: string) {
  await withTransaction(pool, async () => {
    await countRows(pool, url);
  });
}
