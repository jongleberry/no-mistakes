import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const globalThis = {
  fetch(url) {
    return url;
  },
};

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await globalThis.fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
