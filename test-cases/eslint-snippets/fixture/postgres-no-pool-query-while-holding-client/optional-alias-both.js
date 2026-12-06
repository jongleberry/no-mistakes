import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  const client = await pool.connect();
  let alias;
  if (flag) alias = client;
  else alias = client;
  alias?.release();
  return pool.query("select 1");
}
