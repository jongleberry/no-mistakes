import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id, cached) {
  const client = await pool.connect();
  if (cached) client.release();
  else client.release();
  return pool.query("select id from orders where id = $1", [id]);
}
