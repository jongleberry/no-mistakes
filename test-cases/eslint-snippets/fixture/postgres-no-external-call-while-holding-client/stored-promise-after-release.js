import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(url) {
  const client = await pool.connect();
  let pending;
  try {
    const started = fetch(url);
    pending = started;
    void fetch(url);
  } finally {
    client.release();
  }
  await pending;
}
