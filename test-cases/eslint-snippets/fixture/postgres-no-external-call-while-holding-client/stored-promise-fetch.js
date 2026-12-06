import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(url) {
  const client = await pool.connect();
  try {
    const pending = fetch(url);
    await pending;
  } finally {
    client.release();
  }
}
