import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    const pending = [fetch("https://example.invalid/orders/" + id)];
    await client.query("select id from orders where id = $1", [id]);
    return pending.length;
  } finally {
    client.release();
  }
}
