import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(skip) {
  const client = await pool.connect();
  do {
    if (skip) break;
    client.release();
  } while (false);
  return pool.query("select 1");
}
