import type { Pool } from "pg";

declare const other: Pool;

// A write to a property leaves `db` on the same pool.
export async function propertyWrite(db: Pool) {
  db.options.max = 1;
  const client = await db.connect();
  await db.query("SELECT 1");
  client.release();
}

export async function releasedFirst(db: Pool) {
  db.options.max = 1;
  const client = await db.connect();
  client.release();
  await db.query("SELECT 1");
}

export async function assigned(db: Pool) {
  const client = await db.connect();
  db = other;
  await db.query("SELECT 1");
  client.release();
}
