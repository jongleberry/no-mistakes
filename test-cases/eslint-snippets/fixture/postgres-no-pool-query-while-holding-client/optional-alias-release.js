import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  const client = await pool.connect();
  let alias;
  if (flag) alias = client;
  alias?.release();
  try {
    return await pool.query("select 1");
  } finally {
    if (!flag) client.release();
  }
}
