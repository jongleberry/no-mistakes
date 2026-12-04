import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function publishOrder(id, audit) {
  const client = await pool.connect();
  try {
    await audit.flush(id);
  } finally {
    client.release();
  }
}
