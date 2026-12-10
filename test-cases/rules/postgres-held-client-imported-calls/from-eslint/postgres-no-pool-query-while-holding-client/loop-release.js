import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrders(ids) {
  const client = await pool.connect();
  for (const id of ids) {
    await client.query("select id from orders where id = $1", [id]);
    client.release();
  }
  return pool.query("select id from orders");
}
