import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    const { query } = client;
    return await query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
