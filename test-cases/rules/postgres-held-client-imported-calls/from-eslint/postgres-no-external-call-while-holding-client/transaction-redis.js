import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

export async function publishOrder(id, withTransaction) {
  return withTransaction(pool, async (tx) => {
    await tx.query("select id from orders where id = $1", [id]);
    await redis.set("order:" + id, "1");
  });
}
