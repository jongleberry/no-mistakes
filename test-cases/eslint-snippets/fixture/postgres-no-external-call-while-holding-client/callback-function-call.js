import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

async function send(cache) {
  await cache.set("order", "1");
}

async function run(task, cache) {
  await task.call(null, cache);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await run(send, redis);
  } finally {
    client.release();
  }
}
