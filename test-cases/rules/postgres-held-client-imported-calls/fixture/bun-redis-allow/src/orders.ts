import { redis } from "bun";
import { pool } from "./db";

export async function loadCachedOrder(orderId: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [orderId]);
    await Bun.redis.get(`order:${orderId}`);
    await redis.get(`order:${orderId}`);
  } finally {
    client.release();
  }
}
