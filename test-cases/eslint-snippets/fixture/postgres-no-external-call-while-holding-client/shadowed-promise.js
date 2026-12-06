import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const Promise = {
  all(items) {
    return items.length;
  },
};

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await Promise.all([fetch("https://example.invalid/orders/" + id)]);
  } finally {
    client.release();
  }
}
