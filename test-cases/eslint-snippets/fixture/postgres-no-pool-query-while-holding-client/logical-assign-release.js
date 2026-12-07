import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  let skip = true;
  const client = await pool.connect();
  skip ||= client.release();
  try {
    return await pool.query("select 1");
  } finally {
    if (!skip) client.release();
  }
}
