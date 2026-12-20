import { redis as bunRedis } from "bun";
import { createClient } from "redis";
import { pool } from "./db";

const nodeRedis = createClient({ url: "redis://cache.example.invalid:6379" });

export async function loadOrder(orderId: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [orderId]);
    await nodeRedis.get(`node:${orderId}`);
    await Bun.redis.get(`global:${orderId}`);
    await bunRedis.get(`bun:${orderId}`);
  } finally {
    client.release();
  }
}
