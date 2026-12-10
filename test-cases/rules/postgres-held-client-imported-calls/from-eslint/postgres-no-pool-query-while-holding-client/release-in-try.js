import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    client.release();
  } catch (error) {
    console.error(error);
  }
  return pool.query("select id from orders where id = $1", [id]);
}
