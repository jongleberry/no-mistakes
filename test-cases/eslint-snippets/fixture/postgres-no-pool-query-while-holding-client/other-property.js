import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const holder = { cache: new Map() };
  const client = await pool.connect();
  await holder.cache.query("select 1");
  await holder.missing.query("select 1");
  client.release();
}
