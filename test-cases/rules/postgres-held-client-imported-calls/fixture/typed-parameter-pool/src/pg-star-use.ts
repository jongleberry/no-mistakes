import type { Client, Pool } from "./pg-star";

export async function starType(db: Pool) {
  const client = await db.connect();
  await db.query("SELECT 1");
  client.release();
}

export async function otherExport(db: Client) {
  await db.connect();
  await db.query("SELECT 1");
}
