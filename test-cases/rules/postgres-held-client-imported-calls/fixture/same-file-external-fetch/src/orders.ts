import { pool } from "./db";

async function notify(id: string) {
  return fetch("https://example.invalid/orders/" + id);
}

export async function publishOrder(id: string) {
  const client = await pool.connect();
  try {
    await client.query("select id from orders where id = $1", [id]);
    await notify(id);
  } finally {
    client.release();
  }
}
