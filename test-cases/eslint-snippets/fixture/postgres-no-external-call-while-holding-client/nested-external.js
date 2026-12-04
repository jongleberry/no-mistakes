import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

async function inner(id) {
  await redis.set("order:" + id, "1");
}

async function outer(id) {
  await inner(id);
}

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await outer(id);
  } finally {
    client.release();
  }
}
