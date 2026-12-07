import { Pool } from "pg";

export async function loadOrder() {
  let pool = new Pool({ host: "primary.example.invalid" });
  pool = new Pool({ host: "replica.example.invalid" });
  const client = await pool.connect();
  try {
    await pool.query("select 1");
  } finally {
    client.release();
  }
}
