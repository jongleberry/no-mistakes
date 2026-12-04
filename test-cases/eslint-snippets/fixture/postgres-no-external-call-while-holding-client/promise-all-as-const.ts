import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await Promise.all([fetch("https://example.invalid/orders/" + id)] as const);
  } finally {
    client.release();
  }
}
