import { createClient } from "redis";
import { pool } from "./db";
import { flushMetrics, publishCache } from "./publish";

const cache = createClient();

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await publishCache(id);
    await flushMetrics(id);
    await cache.set(id, "published");
  } finally {
    client.release();
  }
}
