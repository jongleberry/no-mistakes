import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(stop) {
  const client = await pool.connect();
  try {
    if (stop) return;
    client.release();
  } finally {
    await pool.query("select 1");
  }
}
