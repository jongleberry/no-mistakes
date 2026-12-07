import { createPool } from "./pools";

const pool = createPool();

export async function loadOrder(id) {
  const client = await pool.connect();
  try {
    return await pool.query("select id from orders where id = $1", [id]);
  } finally {
    client.release();
  }
}
