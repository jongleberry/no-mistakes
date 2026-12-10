import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  let client;
  try {
    client = await pool.connect();
    return await client.query("select id from orders where id = $1", [id]);
  } catch {
    return await pool.query("select 1");
  } finally {
    client?.release();
  }
}
