import { Pool } from "@example/pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
