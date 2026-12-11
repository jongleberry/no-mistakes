import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    let response;
    await (response = fetch("https://example.invalid/orders/" + id));
  } finally {
    client.release();
  }
}
