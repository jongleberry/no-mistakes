import { createPool } from "./pools";

const pool = createPool("orders.example.invalid");

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
