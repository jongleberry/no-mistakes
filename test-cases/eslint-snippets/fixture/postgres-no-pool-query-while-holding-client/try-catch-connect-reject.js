import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  try {
    const client = await pool.connect();
    return client;
  } catch {
    return await pool.query("select 1");
  }
}
