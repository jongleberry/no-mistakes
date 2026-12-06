import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  const client = await pool.connect();
  flag ? client.release() : client.release();
  return pool.query("select 1");
}
