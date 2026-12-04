import { Queue } from "bullmq";
import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const queue = new Queue("orders");
const redis = new Redis("redis://example.invalid");

async function enqueue(id) {
  await queue.add("publish", { id });
  await redis.set("order:" + id, "1");
}

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await enqueue(id);
  } finally {
    client.release();
  }
}
