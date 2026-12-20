import { pool } from "./db";

export async function loadOrderThenWarmCache(orderId: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [orderId]);
  } finally {
    client.release();
  }
  await Bun.redis.get(`order:${orderId}`);
}
