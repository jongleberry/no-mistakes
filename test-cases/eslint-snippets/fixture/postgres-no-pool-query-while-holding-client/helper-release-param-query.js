import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  function read(db) {
    client.release();
    return db.query("select 1");
  }
  return read(pool);
}
