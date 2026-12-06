import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  let client;
  try {
    client = await pool.connect();
    await client.query("select 1");
    client.release();
  } finally {
    await pool.query("select 2");
  }
}
