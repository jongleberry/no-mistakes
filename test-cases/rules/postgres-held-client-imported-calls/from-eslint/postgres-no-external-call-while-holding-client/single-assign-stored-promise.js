import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function run(id) {
  const client = await pool.connect();
  try {
    let pending;
    pending = fetch("https://example.invalid/orders/" + id);
    await pending;
  } finally {
    client.release();
  }
}
