import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  function read() {
    client.release();
    return pool.query("select 1");
  }
  return read();
}
