import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  const alias = client;
  const again = alias;
  again.release();
  return pool.query("select id from orders where id = $1", [id]);
}
