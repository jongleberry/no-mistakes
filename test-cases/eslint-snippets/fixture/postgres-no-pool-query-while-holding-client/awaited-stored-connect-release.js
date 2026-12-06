import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const pending = pool.connect();
  const client = await pending;
  client.release();
  return await pool.query("select 1");
}
