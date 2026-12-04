import Redis from "ioredis";
import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const redis = new Redis("redis://example.invalid");

async function inner(connection) {
  await connection.connect();
}

async function outer(connection) {
  await inner(connection);
}

export async function publishOrder() {
  const client = await pool.connect();
  try {
    await outer(redis);
  } finally {
    client.release();
  }
}
