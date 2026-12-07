import { pool } from "./db";
import { flushMetrics, publishCache } from "./publish";

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await publishCache(id);
    await flushMetrics(id);
  } finally {
    client.release();
  }
}
