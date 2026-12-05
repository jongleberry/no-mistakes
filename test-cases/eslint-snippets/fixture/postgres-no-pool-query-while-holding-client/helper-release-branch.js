import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder(flag) {
  const client = await pool.connect();
  function done() {
    if (flag) client.release();
  }
  done();
  return pool.query("select 1");
}
