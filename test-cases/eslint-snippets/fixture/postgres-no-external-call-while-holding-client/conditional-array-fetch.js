import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await Promise.all(id ? [fetch("https://example.invalid/orders/" + id)] : [client.query("select 1")]);
  } finally {
    client.release();
  }
}
