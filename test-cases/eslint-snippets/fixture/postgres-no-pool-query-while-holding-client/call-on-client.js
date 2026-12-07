import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });
const other = new Pool({ host: "other.example.invalid" });
const query = pool.query;

export async function loadOrder() {
  const client = await pool.connect();
  try {
    await query.call(client, "select 1");
    return await query.call(other, "select 1");
  } finally {
    client.release();
  }
}
