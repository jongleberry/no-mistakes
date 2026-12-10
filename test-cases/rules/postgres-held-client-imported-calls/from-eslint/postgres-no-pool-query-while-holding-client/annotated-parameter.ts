import type { Pool } from "pg";

export async function loadOrder(pool: Pool, id: string) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
