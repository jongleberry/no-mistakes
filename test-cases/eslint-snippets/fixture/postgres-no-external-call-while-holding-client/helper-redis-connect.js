import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

async function start(connection) {
  await connection.connect();
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await start(redis);
  } finally {
    client.release();
  }
}
