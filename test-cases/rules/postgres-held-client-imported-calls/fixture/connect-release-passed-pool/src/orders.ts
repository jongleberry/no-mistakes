import { pool } from "./db";
import { loadLines } from "./order-lines";

export async function loadOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    return await loadLines(pool, id);
  } finally {
    client.release();
  }
}
