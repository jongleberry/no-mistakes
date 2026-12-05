import { Pool } from "pg";

const pool = new Pool({ host: "example.invalid" });

export async function loadOrder() {
  const client = await pool.connect();
  class Later {
    result = pool.query("select 1");
    load() {
      return pool.query("select 1");
    }
  }
  void Later;
  client.release();
  return pool.query("select 1");
}
