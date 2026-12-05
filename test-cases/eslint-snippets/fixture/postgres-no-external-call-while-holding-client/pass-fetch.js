import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

async function run(fn) {
  await fn();
}

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await run(fetch);
  } finally {
    client.release();
  }
}
