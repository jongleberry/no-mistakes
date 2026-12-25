import { Pool } from "pg";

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

const pool = new Pool();

async function configuredCount(db: Pool) {
  db.options.max = 1;
  return db.query("SELECT 1");
}

async function reassignedCount(db: Pool) {
  db = other;
  return db.query("SELECT 1");
}

export async function throughHelper() {
  const client = await pool.connect();
  await configuredCount(pool); // reported
  await reassignedCount(pool);
  client.release();
}

export async function throughAlias() {
  const same = pool;
  same.options.max = 1;
  const client = await pool.connect();
  await same.query("SELECT 1"); // reported
  client.release();
}

export async function throughReleasedAlias() {
  const same = pool;
  same.options.max = 1;
  const client = await pool.connect();
  client.release();
  await same.query("SELECT 1");
}
