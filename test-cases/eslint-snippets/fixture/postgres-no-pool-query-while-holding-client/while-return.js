import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  while (flag) {
    const client = await pool.connect();
    return client;
  }
  return pool.query("select 1");
}
