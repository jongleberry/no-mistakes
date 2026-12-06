import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(more) {
  const client = await pool.connect();
  try {
    await ((p) => p.query("select 1"))(pool);
    await ((a, b) => a.query("select 1"))(pool, ...more);
  } finally {
    client.release();
  }
}
