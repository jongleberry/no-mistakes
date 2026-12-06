import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  try {
    const client = await pool.connect();
    throw new Error(client.escapeLiteral("x"));
  } catch {
    return pool.query("select 1");
  }
}
