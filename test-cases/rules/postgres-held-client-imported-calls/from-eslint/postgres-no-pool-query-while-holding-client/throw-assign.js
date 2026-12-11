import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  let client;
  try {
    throw ((client = await pool.connect()), new Error("x"));
  } catch {
    return pool.query("select 1");
  } finally {
    if (client) client.release();
  }
}
