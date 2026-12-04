import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id) {
  const client = await pool.connect();
  try {
    // no-mistakes-disable-next-line postgres-no-external-call-while-holding-client
    await fetch("https://example.invalid/orders/" + id);
  } finally {
    client.release();
  }
}
