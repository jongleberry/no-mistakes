import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  let client;
  try {
    return ((client = await pool.connect()), 0);
  } finally {
    await pool.query("select 1");
    client?.release();
  }
}
