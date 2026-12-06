import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await redis.set("order:" + id, "1");
  } finally {
    client.release();
  }
}
