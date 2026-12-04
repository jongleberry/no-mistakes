import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    await (async () => {
      await fetch("https://example.invalid/orders/" + id);
    })();
  } finally {
    client.release();
  }
}
